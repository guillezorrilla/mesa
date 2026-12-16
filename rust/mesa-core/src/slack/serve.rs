//! `mesa slack serve`: the listener, which holds Slack's socket and hands each mention on.

use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, channel};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::launch_agent::{Agent, Threw};
use crate::shared::self_path::me;
use crate::slack::links::{End, Took};
use crate::slack::{check, links, mark, mentions, settings, tokens};

/// The profile's LaunchAgent for the listener.
pub(crate) fn agent(call: &Call) -> Result<Agent, Failure> {
    Agent::slack(call).ok_or_else(|| Failure::internal("no home folder for the LaunchAgent"))
}

fn threw(Threw(code, message): Threw) -> Failure {
    Failure::new(code, message)
}

/// The LaunchAgent running from the start: a listener that ran reads the tokens kept now.
pub(crate) fn install(call: &Call) -> Result<(), Failure> {
    mark::retire(&mark::file(call))
        .ok_or_else(|| Failure::internal("the listener's state could not be written"))?;
    let renewed = agent(call)?.renew(me().as_deref());
    let unknown = || Failure::internal("the Slack listener could not be installed");
    renewed.ok_or_else(unknown)?.map_err(threw)?;
    Ok(())
}

/// The LaunchAgent gone, and any listener told to end.
pub(crate) fn uninstall(call: &Call) -> Result<bool, Failure> {
    let agent = agent(call)?;
    let installed = agent.exists();
    if installed {
        agent.uninstall().map_err(threw)?;
    }
    mark::retire(&mark::file(call));
    Ok(installed)
}

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let (install_it, uninstall_it) = (call.values.given("install"), call.values.given("uninstall"));
    if install_it && uninstall_it {
        return Err(Failure::usage("give --install or --uninstall, not both"));
    }
    if uninstall_it {
        let removed = uninstall(call)?;
        let text = match removed {
            true => "the Slack listener is uninstalled",
            false => "the Slack listener was not installed",
        };
        let data = json!({"installed": false, "removed": removed});
        return Ok(say_data(call.json, &data, text));
    }
    settings::read(call)?.ok_or_else(settings::not_connected)?;
    let tokens = tokens::read(&crate::profile::context::current(call))?
        .ok_or_else(settings::not_connected)?;
    if install_it {
        install(call)?;
        let data = json!({"installed": true});
        let text = "the Slack listener is installed";
        return Ok(say_data(call.json, &data, text));
    }
    listen(call, &tokens.app)
}

/// Runs the listener until it is let go or Slack refuses it for good, which is no failure:
/// launchd starts a failed one again.
fn listen(call: &Call, app: &str) -> Result<ExitCode, Failure> {
    let root = crate::profile::context::path_of(call, "root");
    let lock = Path::new(&root).join("slack-listener.lock");
    let unwritable = || Failure::internal("the listener's state could not be written");
    // One told to end may need a moment.
    let Ok(_lock) = crate::shared::state::Lock::wait(&lock, 20, 100).ok_or_else(unwritable)? else {
        let message = "a Slack listener already runs for this profile";
        return Err(Failure::new("locked", message));
    };
    let mut mark = mark::Mark::start(mark::file(call)).ok_or_else(unwritable)?;
    let file = mentions::file(call);
    let verbose = call.values.given("verbose");
    let (hand, taken) = channel();
    for mention in mentions::waiting(&file) {
        let _ = hand.send(mention);
    }
    let worker = {
        let (call, file) = (call.clone(), file.clone());
        std::thread::spawn(move || work(&call, &file, taken))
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
                let _ = hand.send(mention);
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

/// Checks each mention in turn, off the loop that acks, and hands an accepted one on, then drops its
/// text.
fn work(call: &Call, file: &Path, taken: Receiver<Value>) {
    for mention in taken {
        match check::check(call, file, &mention) {
            Ok(true) => crate::slack::hand::hand(call, &mention),
            Ok(false) => {}
            // Its text stays, so the next start checks it again.
            Err(failure) => {
                eprintln!("{} was not checked: {}", mention["id"], failure.message);
                continue;
            }
        }
        let id = mention["id"].as_str().unwrap_or_default();
        if mentions::settle(file, id).is_none() {
            eprintln!("{id} could not be settled");
        }
    }
}
