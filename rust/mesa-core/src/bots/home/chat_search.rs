//! `mesa bots chats <name> --search`: the bot's chats and workers with the words in their title, then
//! those where they were said, newest first. It reads the transcripts the agents keep, as
//! `mesa history search` does, and opens or wakes nothing.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::crew::{self, Crew};
use crate::bots::home::brief::is_brief;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sessions::native::conversation_search::{Transcripts, excerpt};

/// The newest conversations whose text is read.
const READ: usize = 200;
const HITS: usize = 50;

pub(super) fn search(call: &Call, bot: &Value, words: &str) -> Result<ExitCode, Failure> {
    let wanted: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    if wanted.is_empty() {
        return Err(Failure::usage("nothing to search for: --search is empty"));
    }
    let crew = Crew::load(call)?;
    let board = crew::board(call)?;
    let all = own(&crew, bot["name"].as_str().unwrap_or_default());
    let row = |r: &Value| {
        let mut now = board
            .iter()
            .find(|b| b["id"] == r["id"])
            .unwrap_or(r)
            .clone();
        now["managed"] = json!(true);
        let mut row = crate::cli::commands::agent_row(&now);
        row["what"] = json!(what(r));
        row["name"] = json!(title(r));
        row["at"] = r
            .pointer("/lastState/at")
            .unwrap_or(&r["startedAt"])
            .clone();
        row
    };
    let (titled, rest): (Vec<&Value>, Vec<&Value>) = all.into_iter().partition(|r| {
        let title = title(r).to_lowercase();
        wanted.iter().all(|word| title.contains(word))
    });
    let mut chats: Vec<Value> = titled.into_iter().map(row).collect();
    let (said, unread) = said_in(&rest, &wanted);
    chats.extend(said.into_iter().map(|(r, said)| {
        let mut row = row(r);
        row["said"] = said;
        row
    }));
    let truncated = unread || chats.len() > HITS;
    chats.truncate(HITS);
    let lines: Vec<String> = chats.iter().map(line).collect();
    let mut text = match lines.is_empty() {
        true => "no chat or worker has those words".to_owned(),
        false => lines.join("\n"),
    };
    if truncated {
        text.push_str("\nolder ones, or the start of long ones, were not searched");
    }
    let data = json!({"bot": bot["name"], "chats": chats, "truncated": truncated});
    Ok(say_data(call.json, &data, &text))
}

fn line(row: &Value) -> String {
    let text = |key: &str| row[key].as_str().unwrap_or_default();
    let said = row["said"]["excerpt"].as_str().map(|s| format!("  {s}"));
    format!(
        "{}  {}  {}{}",
        text("id"),
        text("what"),
        text("name"),
        said.unwrap_or_default()
    )
}

/// The bot's Homes, chats, Slack threads and workers, newest first, each conversation once: a session
/// that was resumed shows as the one it goes on in.
fn own<'a>(crew: &'a Crew, name: &str) -> Vec<&'a Value> {
    let mut own: Vec<&Value> = crew
        .all(name)
        .into_iter()
        .filter_map(|id| crew.record(id))
        .filter(|r| {
            r.get("archivedAt").is_none()
                && r.get("botGroup").is_none()
                && r["agent"] != "terminal"
                && !crew::is_check(r)
                && !crew::is_run(r)
        })
        .collect();
    own.sort_by_key(|r| std::cmp::Reverse((r["startedAt"].as_str(), r["id"].as_str())));
    let mut seen = HashSet::new();
    own.retain(|r| {
        r["agentSessionId"]
            .as_str()
            .is_none_or(|id| seen.insert(id))
    });
    own
}

/// As the Chats tab names it. Mesa's brief, the goal of a chat nobody named, is no title.
fn title(r: &Value) -> String {
    let title = match what(r) {
        "home" => "Home chat".to_owned(),
        _ => crate::sessions::record::store::title(r, ""),
    };
    match is_brief(&title) {
        true => String::new(),
        false => title,
    }
}

fn what(r: &Value) -> &'static str {
    if crew::is_separate(r) {
        "chat"
    } else if r.get("slack").is_some() {
        "thread"
    } else if crew::is_home(r) {
        "home"
    } else {
        "worker"
    }
}

/// The message a transcript was found by, and whether some of its text was not read.
type Newest = (Option<Value>, bool);

/// Those of `rows` with a message that has each of `words`, its newest one, and whether some text
/// was not read.
fn said_in<'a>(rows: &[&'a Value], words: &[String]) -> (Vec<(&'a Value, Value)>, bool) {
    let home = crate::profile::context::home();
    let mut transcripts = Transcripts::default();
    let files: Vec<(&Value, PathBuf)> = rows
        .iter()
        .take(READ)
        .filter_map(|r| {
            let (agent, id) = (r["agent"].as_str()?, r["agentSessionId"].as_str()?);
            Some((*r, transcripts.resolve(&home, agent, id, None)??))
        })
        .collect();
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let read: Vec<(&Value, Option<Newest>)> = std::thread::scope(|scope| {
        let parts = files
            .chunks(files.len().div_ceil(threads).max(1))
            .map(|part| {
                scope.spawn(move || {
                    let read = part.iter().map(|(r, file)| {
                        (
                            *r,
                            newest(file, r["agent"].as_str().unwrap_or_default(), words),
                        )
                    });
                    read.collect::<Vec<_>>()
                })
            });
        let parts: Vec<_> = parts.collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap_or_default())
            .collect()
    });
    let unread = rows.len() > READ || read.iter().any(|(_, r)| r.as_ref().is_none_or(|r| r.1));
    let said = read.into_iter().filter_map(|(r, read)| Some((r, read?.0?)));
    (said.collect(), unread)
}

/// The newest message the person or the agent wrote in the transcript `file` with each of `words`, around the first, and whether the
/// file is longer than what was read; none when it does not read.
fn newest(file: &Path, agent: &str, words: &[String]) -> Option<Newest> {
    let (lines, cut) = crate::agents::reading::turns::tail_lines(file).ok()?;
    let messages = crate::agents::reading::turns::conversation(&lines, agent)?;
    let found = messages.iter().rev().find_map(|message| {
        let low = message.text.to_lowercase();
        if message.tool || is_brief(&message.text) || !words.iter().all(|word| low.contains(word)) {
            return None;
        }
        let around = excerpt(&message.text, &words[0])??;
        Some(json!({"role": message.role, "at": message.at, "excerpt": around}))
    });
    Some((found, cut))
}
