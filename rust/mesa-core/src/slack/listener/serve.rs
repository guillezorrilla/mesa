//! `mesa slack serve`: the listener, which holds Slack's socket and hands each mention on.

use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, add_warning, say_data};
use crate::shared::launch_agent::unattended;
use crate::slack::asks::{check, deliver, hand, threads, unanswered};
use crate::slack::listener::links::{self, End, Took};
use crate::slack::listener::{agent, mark};
use crate::slack::{mentions, settings, tokens};

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let (install_it, uninstall_it) = (call.values.given("install"), call.values.given("uninstall"));
    if install_it && uninstall_it {
        return Err(Failure::usage("give --install or --uninstall, not both"));
    }
    if uninstall_it {
        let removed = agent::uninstall(call)?;
        let text = match removed {
            true => "the Slack listener is uninstalled",
            false => "the Slack listener was not installed",
        };
        let data = json!({"installed": false, "removed": removed});
        return Ok(say_data(call.json, &data, text));
    }
    settings::connected(call)?;
    let tokens = tokens::of(call)?.ok_or_else(settings::not_connected)?;
    if install_it {
        agent::install(call, false)?;
        let mut data = json!({"installed": true});
        let mut text = "the Slack listener is installed".to_owned();
        add_warning(&mut data, &mut text, unattended());
        return Ok(say_data(call.json, &data, &text));
    }
    listen(call, &tokens.app)
}

/// Runs the listener until it is let go or Slack refuses it for good, which is no failure:
/// the system starts a failed one again.
fn listen(call: &Call, app: &str) -> Result<ExitCode, Failure> {
    let root = crate::profile::context::path_of(call, "root");
    let lock = Path::new(&root).join("slack-listener.lock");
    let unwritable = || Failure::internal("the listener's state could not be written");
    // One told to end may need a moment.
    let Ok(_lock) = crate::shared::state::Lock::wait(&lock, 20, 100).ok_or_else(unwritable)? else {
        let message = "a Slack listener already runs for this profile";
        return Err(Failure::new("locked", message));
    };
    let mut mark = mark::Mark::start(call).ok_or_else(unwritable)?;
    crate::shared::interrupt::watch();
    let file = mentions::file(call);
    let verbose = call.values.given("verbose");
    let (hand, taken) = channel();
    // What the listener before this one left.
    let _ = hand.send(());
    let worker = {
        let (call, file) = (call.clone(), file.clone());
        std::thread::spawn(move || work(&call, &file, &taken))
    };
    let ended = links::hold(app, &mut mark, |envelope| {
        if envelope["type"] != "events_api" {
            return Took::Nothing;
        }
        let Some(mention) = mentions::of(&envelope["payload"]) else {
            return Took::Nothing;
        };
        match mentions::save(&file, mention.clone()) {
            Some(true) => {
                if verbose {
                    eprintln!("{}", printed(&mention));
                }
                let _ = hand.send(());
                Took::New
            }
            Some(false) => Took::Nothing,
            None => {
                eprintln!("{} could not be saved", mention["id"]);
                Took::Failed
            }
        }
    });
    drop(hand);
    let _ = worker.join();
    let (data, text) = match ended {
        End::LetGo => (json!({"ended": "let-go"}), "stopped: Slack changed".into()),
        End::Interrupted => (json!({"ended": "interrupted"}), "stopped".into()),
        End::Stopped(reason) => (
            json!({"ended": "stopped", "reason": reason}),
            format!("stopped: {reason}"),
        ),
    };
    Ok(say_data(call.json, &data, &text))
}

/// A mention as --verbose prints it: how long its text is, never the text.
fn printed(mention: &Value) -> Value {
    let mut shown = mention.clone();
    let length = mention["text"].as_str().map_or(0, |t| t.chars().count());
    shown["text"] = json!(format!("({length} characters)"));
    shown
}

/// How often the asks on their way are looked at.
const LOOK: Duration = Duration::from_secs(1);

/// How often it is looked whether a thread's session was unused for long enough to close: the app
/// need not run for it, and nothing else does while no mention comes.
const CLOSES: Duration = Duration::from_secs(60 * 60);

/// Checks each saved mention in turn, off the loop that acks, and hands an accepted one on; while
/// none comes, sees to the asks on their way and to the sessions to close. `saved` says only that there is one to read.
fn work(call: &Call, file: &Path, saved: &Receiver<()>) {
    let mut open = true;
    let mut said = HashSet::new();
    let mut closed: Option<Instant> = None;
    loop {
        if closed.is_none_or(|at| at.elapsed() >= CLOSES) {
            if let Err(failure) = threads::close_unused(call, file) {
                eprintln!("the unused sessions were not closed: {}", failure.message);
            }
            closed = Some(Instant::now());
        }
        let next = saved.recv_timeout(if open { LOOK } else { CLOSES });
        let mut left = false;
        if next != Err(RecvTimeoutError::Disconnected) {
            for mention in mentions::waiting(file) {
                // Its text stays, so the next look takes it again.
                if let Err(failure) = take(call, file, &mention) {
                    left = true;
                    let line = format!("{} was not seen to: {}", mention["id"], failure.message);
                    if said.insert(line.clone()) {
                        eprintln!("{line}");
                    }
                }
            }
        }
        match next {
            Ok(()) => open = true,
            Err(RecvTimeoutError::Timeout) => {
                let sent = unanswered::look(call, file).unwrap_or_else(|failure| {
                    eprintln!("the bots' turns were not looked at: {}", failure.message);
                    true
                });
                open = deliver::look(call, file) || sent || left;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn take(call: &Call, file: &Path, mention: &Value) -> Result<(), Failure> {
    match check::check(call, file, mention)? {
        true => hand::hand(call, file, mention),
        false => Ok(()),
    }
}
