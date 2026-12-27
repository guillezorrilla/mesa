//! packages/core/src/phone/serve/rows.ts: the phone's rows (`phoneRows`, `toPhoneRow`), each
//! waiting row's ask kept until its session changes (`keptAsks`), the queued counts
//! (`queuedRows`), and listen.ts's board look kept for FALLBACK_MS (`board`).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::shared::formats::js_json::truthy;

use super::{FALLBACK_MS, GAP_MS};

/// rows.ts ASK_MAX: the longest `ask` a row carries.
const ASK_MAX: usize = 120;

fn state(s: &Value) -> &str {
    s["lastState"]["state"].as_str().unwrap_or_default()
}

/// lifecycle.ts `asleep`, `exited`, `queued`.
pub(crate) fn asleep(s: &Value) -> bool {
    s["managed"] == true && truthy(&s["sleeping"]) && !truthy(&s["endedAt"])
}
fn exited(s: &Value) -> bool {
    !asleep(s) && (!truthy(&s["alive"]) || matches!(state(s), "done" | "failed" | "stopped"))
}
fn queued(s: &Value) -> bool {
    s["managed"] == true && state(s) == "queued"
}

/// listed.ts `listedSession`: active or recoverable, never Mesa's own plumbing.
fn listed(s: &Value) -> bool {
    let managed = s["managed"] == true;
    let name = s["name"].as_str().unwrap_or_default();
    let setup = managed
        && s["kind"] == "terminal"
        && truthy(&s["parent"])
        && (name == "Setup" || name.starts_with("Setup "));
    let run = managed && s["kind"] == "run";
    let active = managed && (!exited(s) || queued(s));
    let recoverable = managed
        && exited(s)
        && !["backgroundId", "endedAt", "archivedAt", "resumedBy"]
            .iter()
            .any(|k| truthy(&s[*k]))
        && !queued(s);
    !(setup || run) && (active || recoverable)
}

/// A session's title in words: its task's (labels.ts `crewTitle`), else, for one named with a
/// slug, the title of the item it came from, else its own.
pub fn phone_title(row: &Value, id: &str) -> String {
    let text = |v: &Value| v.as_str().filter(|t| !t.is_empty()).map(str::to_owned);
    // Mesa names a session with a slug (auto_name.rs); the item it came from has a title in words.
    let slug = |n: &str| {
        n.contains('-')
            && n.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    text(&row["taskTitle"])
        .or_else(|| {
            text(&row["from"]["title"])
                .filter(|_| !truthy(&row["name"]) && row["agentName"].as_str().is_some_and(slug))
        })
        .unwrap_or_else(|| crate::sessions::record::store::title(row, id))
}

/// `toPhoneRow`.
pub fn to_phone_row(row: &Value) -> Value {
    let id = row["id"].as_str().unwrap_or_default();
    let context = match row["context"]["used"].as_f64() {
        Some(used) if truthy(&row["context"]) => json!((used + 0.5).floor() as i64),
        _ => Value::Null,
    };
    let mut out = json!({
        "id": id,
        "title": phone_title(row, id),
        "project": row.get("project").cloned().unwrap_or(Value::Null),
        "state": row["lastState"]["state"],
        "since": row["lastState"]["at"],
        "context": context,
        "unread": truthy(&row["unread"]),
    });
    if row["agent"] == "terminal" {
        out["terminal"] = json!(true);
    } else if truthy(&row["agent"]) {
        out["agent"] = row["agent"].clone();
    }
    // The session it reports to now (parentNow follows a handoff), so a crew reads as one block.
    if truthy(&row["parentNow"]) {
        out["parent"] = row["parentNow"].clone();
        // Only the kind is needed to show the worker's outcome. Keep the message in the crew.
        if let Some(kind) = row["report"]["kind"].as_str() {
            out["report"] = json!({"kind": kind});
        }
        if row["asking"] == true {
            out["asking"] = json!(true);
        }
    }
    out
}

/// `managedRows`: the board's Mesa sessions, listed or not.
pub fn managed(board: &[Value]) -> impl Iterator<Item = &Value> {
    board.iter().filter(|r| r["managed"] == true)
}

/// `phoneRows`.
pub fn phone_rows(board: &[Value]) -> Vec<Value> {
    managed(board)
        .filter(|r| listed(r))
        .map(to_phone_row)
        .collect()
}

/// `askLine`: a pending prompt in one line, the tool it asks for first.
pub fn ask_line(prompt: &Value) -> Option<String> {
    if prompt["status"] != "pending" {
        return None;
    }
    let summary =
        crate::shared::formats::schema::js_trim(prompt["summary"].as_str().unwrap_or_default());
    let first = summary.split('\n').next().unwrap_or_default();
    let first = first.strip_suffix('\r').unwrap_or(first);
    let line = match prompt["tool"].as_str() {
        Some(tool) if !tool.is_empty() && prompt["kind"] == "permission" => {
            format!("{tool}: {first}")
        }
        _ => first.to_owned(),
    };
    Some(crate::vault::map::clip(&line, ASK_MAX)).filter(|l| !l.is_empty())
}

/// `queuedRows`: each row with how many replies its session has queued.
pub fn queued_rows(rows: Vec<Value>, held: &[Value]) -> Vec<Value> {
    rows.into_iter()
        .map(|mut row| {
            let n = held.iter().filter(|m| m["session"] == row["id"]).count();
            if n > 0 {
                row["queued"] = json!(n);
            }
            row
        })
        .collect()
}

/// The listener's look and asks, shared by every call and the loop.
#[derive(Default)]
pub struct Kept {
    look: Mutex<Look>,
    asks: Mutex<HashMap<String, Ask>>,
}

#[derive(Default)]
struct Look {
    looked: Option<(i64, Vec<Value>)>,
    fresh: bool,
}

struct Ask {
    key: String,
    line: Option<String>,
    read_at: Instant,
    retry: bool,
}

impl Ask {
    fn fresh(&self, now: Instant) -> bool {
        self.line.is_some()
            || now.duration_since(self.read_at) < Duration::from_millis(GAP_MS as u64)
    }
}

impl Kept {
    /// listen.ts `board`: the last look while no change was seen within FALLBACK_MS, else a new
    /// one. A look in flight holds the lock, so calls that come meanwhile share it.
    pub fn board(&self, call: &Call) -> Result<Vec<Value>, String> {
        let mut look = self.look.lock().map_err(|_| "poisoned")?;
        let now = crate::shared::state::now_ms();
        if look.fresh
            && let Some((at, rows)) = &look.looked
            && now - at < FALLBACK_MS
        {
            return Ok(rows.clone());
        }
        look.fresh = true;
        let rows = if crate::sessions::board::list::empty(call).is_some() {
            Some(Vec::new())
        } else {
            crate::sessions::board::look::phone(call).and_then(Result::ok)
        };
        let Some(rows) = rows else {
            look.fresh = false;
            return Err("mesa phone serve does not answer this board in Rust yet".into());
        };
        look.looked = Some((now, rows.clone()));
        Ok(rows)
    }

    /// A change was seen: the next look reads the board again.
    pub fn stale(&self) {
        if let Ok(mut look) = self.look.lock() {
            look.fresh = false;
        }
    }

    /// `keptAsks`' `forget`: session `id`'s hook log changed.
    pub fn forget(&self, id: &str) {
        if let Ok(mut asks) = self.asks.lock() {
            asks.remove(id);
        }
    }

    /// A hook can precede the dialog. Give it time to appear even on a busy board.
    pub(super) fn take_retry(&self, now: Instant) -> bool {
        let Ok(mut asks) = self.asks.try_lock() else {
            return false;
        };
        let Some(ask) = asks.values_mut().find(|ask| ask.retry && !ask.fresh(now)) else {
            return false;
        };
        ask.retry = false;
        true
    }

    pub fn asked(&self, call: &Call, rows: Vec<Value>) -> Vec<Value> {
        self.with_asks(rows, Instant::now(), |id| {
            crate::cli::output::quietly(|| crate::sessions::answer::pending::prompt(call, id))
                .and_then(Result::ok)
                .as_ref()
                .and_then(ask_line)
        })
    }

    fn with_asks(
        &self,
        mut rows: Vec<Value>,
        now: Instant,
        mut read: impl FnMut(&str) -> Option<String>,
    ) -> Vec<Value> {
        let Ok(mut asks) = self.asks.lock() else {
            return rows;
        };
        let waiting = |r: &Value| matches!(state_of(r), "waiting-permission" | "waiting-question");
        asks.retain(|id, _| rows.iter().any(|row| waiting(row) && row["id"] == *id));
        for row in rows.iter_mut().filter(|r| waiting(r)) {
            let id = row["id"].as_str().unwrap_or_default();
            let key = format!(
                "{} {}",
                crate::sessions::host::client::js_string(&row["state"]),
                crate::sessions::host::client::js_string(&row["since"])
            );
            let previous = asks.get(id).filter(|ask| ask.key == key);
            let line = match previous {
                Some(ask) if ask.fresh(now) => ask.line.clone(),
                _ => {
                    let line = read(id);
                    // Schedule only the first miss. Later misses expire without adding polls.
                    let retry = line.is_none() && previous.is_none();
                    asks.insert(
                        id.to_owned(),
                        Ask {
                            key,
                            line: line.clone(),
                            read_at: now,
                            retry,
                        },
                    );
                    line
                }
            };
            if let Some(line) = line {
                row["ask"] = json!(line);
            }
        }
        rows
    }
}

fn state_of(row: &Value) -> &str {
    row["state"].as_str().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_board_prompt_retries_after_other_changes() {
        let kept = Kept::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        for state in ["waiting-permission", "waiting-question"] {
            let rows = || vec![json!({"id": "tide1234", "state": state, "since": "today"})];
            kept.with_asks(rows(), start, |_| None);
            for ms in [200, 400, 2400] {
                assert!(!kept.take_retry(at(ms)));
                kept.with_asks(rows(), at(ms), |_| panic!("retried too soon"));
            }
            assert!(kept.take_retry(at(2500)));
            kept.with_asks(rows(), at(2500), |_| None);
            assert!(!kept.take_retry(at(15000)));
            let late = kept.with_asks(rows(), at(15000), |_| Some("Continue?".into()));
            assert_eq!(late[0]["ask"], "Continue?");
            let cached = kept.with_asks(rows(), at(30000), |_| panic!("read a known prompt"));
            assert_eq!(cached, late);
        }
    }

    #[test]
    fn a_row_is_cut_and_asked_as_the_phone_shows_it() {
        let row = json!({"id": "abcd1234", "managed": true, "alive": true, "agent": "claude",
            "kind": "interactive", "goal": " Fix it\nmore", "context": {"used": 41.5},
            "lastState": {"state": "working", "at": "2026-12-01T10:00:00.000Z"}});
        assert!(listed(&row));
        let phone = to_phone_row(&row);
        assert_eq!(phone["title"], "Fix it");
        assert_eq!(phone["context"], 42);
        assert_eq!(phone["project"], Value::Null);
        assert_eq!(phone["agent"], "claude");
        assert!(phone.get("parent").is_none());
        let mut worker = row.clone();
        worker["parentNow"] = json!("c0c0c0c0");
        worker["name"] = json!("tide-legend");
        worker["taskTitle"] = json!("Show the tide legend");
        worker["lastState"]["state"] = json!("idle");
        worker["report"] = json!({"kind": "failed", "message": "The legend overlaps"});
        let worker = to_phone_row(&worker);
        assert_eq!(worker["parent"], "c0c0c0c0");
        assert_eq!(worker["title"], "Show the tide legend");
        assert_eq!(worker["state"], "idle");
        assert_eq!(worker["report"], json!({"kind": "failed"}));
        let mut imported = row.clone();
        imported["agentName"] = json!("tide-legend");
        imported["from"] = json!({"title": "Legend for the tide map"});
        assert_eq!(phone_title(&imported, "x"), "Legend for the tide map");
        imported["name"] = json!("release-fix");
        assert_eq!(phone_title(&imported, "x"), "release-fix");
        imported["name"] = json!("My legend");
        assert_eq!(phone_title(&imported, "x"), "My legend");
        let mut plain = row.clone();
        plain["agent"] = json!("terminal");
        let plain = to_phone_row(&plain);
        assert_eq!(plain["terminal"], true);
        assert!(plain.get("agent").is_none());
        let mut run = row.clone();
        run["kind"] = json!("run");
        assert!(!listed(&run));
        let prompt = json!({"status": "pending", "kind": "permission", "tool": "Bash", "summary": "ls\nmore"});
        assert_eq!(ask_line(&prompt).as_deref(), Some("Bash: ls"));
        let held = vec![
            json!({"session": "abcd1234"}),
            json!({"session": "abcd1234"}),
        ];
        assert_eq!(queued_rows(vec![phone], &held)[0]["queued"], 2);
    }
}
