//! `mesa bots waits add`: what to wait for read and checked, the pull request looked at once, and the
//! wait put on the bot's record.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use super::{KINDS, due, is_open, kept, ledger, limits, line, reason, shown};
use crate::automations::{scheduler, triggers::one_pull};
use crate::bots::{items, note::memory, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, add_warning, say_data};
use crate::prs::reach::{failure::unwrap, link::of_url, provider::cli_of};
use crate::shared::formats::schema::iso_ms;
use crate::shared::local_time;
use crate::shared::state::{iso, now_ms};

const NOTE_CHARS: usize = 2_000;
const DAY_MS: i64 = 86_400_000;
/// How long a wait on a pull request lasts, and the most it may.
const DAYS: i64 = 7;
const MOST_DAYS: i64 = 30;

pub(super) fn add(call: &Call) -> Result<ExitCode, Failure> {
    let name = memory::named(call, Some(call.arg("name")))?;
    let bot = store::get(call, &name)?;
    let note = items::checked(call.arg("note"), "the note", NOTE_CHARS)?;
    let now = now_ms();
    let mut wait = Map::new();
    wait.insert("id".into(), json!(crate::tasks::create::short_id()));
    let flag = |key: &str| call.values.value(key);
    let pull = match (flag("at"), flag("pr")) {
        (Some(at), None) => {
            if flag("for").is_some() || flag("days").is_some() {
                return Err(Failure::usage("--for and --days go with --pr"));
            }
            wait.insert("for".into(), json!("time"));
            wait.insert("at".into(), json!(iso(later(at, now)?)));
            None
        }
        (None, Some(url)) => Some(on_pull(&mut wait, url, flag("for"), flag("days"), now)?),
        _ => {
            return Err(Failure::usage(
                "say what to wait for: --at \"YYYY-MM-DD HH:MM\", or --pr <url> --for checks|review|comment|closed",
            ));
        }
    };
    wait.insert("note".into(), json!(note));
    if let Some(item) = flag("item") {
        wait.insert("item".into(), open_item(call, &bot, item)?);
    }
    let session = crate::profile::context::window_id();
    if let Some(session) = &session {
        wait.insert("session".into(), json!(session));
    }
    wait.insert("createdAt".into(), json!(iso(now)));
    let mut wait = Value::Object(wait);
    let ledger = ledger(call)?;
    if let Some(since) = heard(&ledger, &wait) {
        wait["since"] = json!(iso(since));
    }
    // Something said since the last wait is no refusal: the bot hears of it at the next tick.
    let over = pull.and_then(|pull| due::happened(&wait, &pull));
    if let Some(over) = over.filter(|over| over.get("event").is_none()) {
        let message = format!("nothing to wait for: {}", super::wake::outcome(&over));
        return Err(Failure::usage(message));
    }
    if session.is_some() {
        limits::again(call, &name, &ledger, wait["url"].as_str())?;
    }
    keep(call, &bot, &ledger, &wait)?;
    let (tasks, _) = crate::tasks::commands::peek(&items::file(call))?;
    let mut data = shown(&wait, None, &tasks);
    let mut text = line(&data);
    add_warning(&mut data, &mut text, scheduler::missing(call, true));
    Ok(say_data(call.json, &data, &text))
}

/// When the same session last heard of a review or a comment there: what came while it dealt with that
/// is new to it. From the start of that second, as the forges keep no finer time.
fn heard(ledger: &Map<String, Value>, wait: &Value) -> Option<i64> {
    let said = |value: &Value| value == "review" || value == "comment";
    if !said(&wait["for"]) {
        return None;
    }
    let runs = ledger["runs"].as_array()?.iter();
    let heard = runs.map(|run| &run["trigger"]).filter(|t| {
        said(&t["value"]) && t["prUrl"] == wait["url"] && t["session"] == wait["session"]
    });
    let last = heard.filter_map(|t| iso_ms(t["at"].as_str()?)).max()?;
    Some(last / 1_000 * 1_000 - 1)
}

/// Puts `wait` on the record of `bot`, when it has room for one more and not this one already.
fn keep(
    call: &Call,
    bot: &Value,
    ledger: &Map<String, Value>,
    wait: &Value,
) -> Result<(), Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    store::edit(call, &bot["id"], |record| {
        let now = Value::Object(record.clone());
        let open: Vec<&Value> = kept(&now).iter().filter(|w| is_open(ledger, w)).collect();
        if open.len() >= limits::OPEN {
            return Err(Failure::usage(format!(
                "{name} has {} open waits, the most there can be: cancel one (mesa bots waits {name})",
                open.len()
            )));
        }
        let same = |w: &&&Value| {
            wait["url"].is_string() && ["url", "for", "session"].iter().all(|k| w[k] == wait[k])
        };
        if let Some(same) = open.iter().find(same) {
            let id = same["id"].as_str().unwrap_or_default();
            return Err(Failure::usage(format!(
                "there is this wait already, {id}: {}",
                reason(same)
            )));
        }
        let waits = record.entry("waits").or_insert_with(|| json!([]));
        if let Some(waits) = waits.as_array_mut() {
            waits.push(wait.clone());
        }
        Ok(())
    })?
    .ok_or_else(|| store::unknown(name))?
}

/// The pull request at `url`, and what `wait` is for there.
fn on_pull(
    wait: &mut Map<String, Value>,
    url: &str,
    what: Option<&str>,
    days: Option<&str>,
    now: i64,
) -> Result<one_pull::Pull, Failure> {
    let Some((provider, repo, number)) = of_url(url) else {
        let message = format!("--pr takes a pull request of GitHub or Bitbucket, not {url}");
        return Err(Failure::usage(message));
    };
    let what = what
        .filter(|what| KINDS[1..].contains(what))
        .ok_or_else(|| {
            let kinds = KINDS[1..].join(", ");
            Failure::usage(format!(
                "say what of the pull request to wait for: --for is {kinds}"
            ))
        })?;
    let days = match days.map(str::parse::<i64>) {
        None => DAYS,
        Some(Ok(days)) if (1..=MOST_DAYS).contains(&days) => days,
        Some(_) => {
            let message = format!("--days is a whole number from 1 to {MOST_DAYS}");
            return Err(Failure::usage(message));
        }
    };
    crate::profile::managed::rules::on("forges.enabled")?;
    let pull = unwrap(cli_of(provider).0, one_pull::read(provider, &repo, number))?;
    wait.insert("for".into(), json!(what));
    wait.insert(
        "pr".into(),
        crate::shared::formats::js_json::number(pull.number),
    );
    wait.insert("url".into(), json!(pull.url));
    if let Some(said) = pull.last_said() {
        wait.insert("since".into(), json!(iso(said)));
    }
    wait.insert("expiresAt".into(), json!(iso(now + days * DAY_MS)));
    Ok(pull)
}

/// The task id of the open item `id` of `bot`.
fn open_item(call: &Call, bot: &Value, id: &str) -> Result<Value, Failure> {
    let (tasks, _) = crate::tasks::commands::peek(&items::file(call))?;
    let item = &tasks[items::position(&tasks, id)?];
    let name = bot["name"].as_str().unwrap_or_default();
    let label = items::label(item);
    if item["graph"] != items::graph(bot) {
        return Err(Failure::usage(format!("{label} is no item of {name}")));
    }
    if crate::tasks::file::is_closed(item) {
        return Err(Failure::usage(format!("{label} is closed")));
    }
    Ok(item["id"].clone())
}

/// The local time `text` in UTC, which must be later than `now`.
fn later(text: &str, now: i64) -> Result<i64, Failure> {
    let said = local_time::said(now);
    let wall = wall(text).ok_or_else(|| {
        let message = format!("--at is a local time such as \"{said}\", not {text}");
        Failure::usage(message)
    })?;
    let at = local_time::utc_of_local(wall)
        .ok_or_else(|| Failure::internal("the time zone does not read"))?;
    if at <= now {
        let message = format!("{text} is past: it is {said} now");
        return Err(Failure::usage(message));
    }
    Ok(at)
}

/// `YYYY-MM-DD HH:MM` in milliseconds as if it were UTC; none for a day or an hour there is not.
fn wall(text: &str) -> Option<i64> {
    let text = text.trim().replacen(' ', "T", 1);
    iso_ms(&format!("{text}:00Z")).filter(|_| text.len() == 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_a_day_and_a_minute_there_is() {
        let of = |text: &str| wall(text).map(iso);
        let friday = Some("2026-01-02T09:00:00.000Z".to_owned());
        assert_eq!(of("2026-01-02 09:00"), friday);
        assert_eq!(of("2026-01-02T09:00"), friday);
        for wrong in [
            "2026-02-30 09:00",
            "2026-01-02 25:00",
            "2026-01-02",
            "Friday at 9",
            "2026-01-02 9:00",
        ] {
            assert_eq!(of(wrong), None, "{wrong}");
        }
    }
}
