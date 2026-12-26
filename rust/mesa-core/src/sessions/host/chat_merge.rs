//! A Structured session's chat from its two sources: the journal its host wrote, and the agent's own
//! transcript. Claude's name each step and message alike, so `merge` matches them. Codex's and
//! Antigravity's do not: the journal is the source for the time a host ran the conversation
//! (`Hosted`), and the transcript has what came before, between and after (`beside`).

use serde_json::Value;

use crate::shared::formats::schema::iso_ms;

/// How far a transcript's clock and the journal's are apart for the same thing.
const SLACK_MS: i64 = 5_000;

fn time(item: &Value) -> Option<i64> {
    item["at"].as_str().and_then(iso_ms)
}

/// When a host ran the conversation: from each of its starts to the last event before the next.
#[derive(Default)]
pub struct Hosted(Vec<(i64, i64)>);

impl Hosted {
    /// From a journal's events, each with its time.
    pub fn of<'a>(events: impl Iterator<Item = (&'a str, &'a str)>) -> Hosted {
        // The first line of an agent's process: Antigravity's, then Codex's.
        let starts = |event: &str| {
            event.contains(r#""subtype":"init""#) || event.contains(r#""id":"initialize#"#)
        };
        let mut spans: Vec<(i64, i64)> = Vec::new();
        for (at, event) in events {
            let Some(at) = iso_ms(at) else { continue };
            match spans.last_mut() {
                Some(span) if !starts(event) => span.1 = at,
                _ => spans.push((at, at)),
            }
        }
        Hosted(spans)
    }

    pub fn never(&self) -> bool {
        self.0.is_empty()
    }

    pub fn covers(&self, at: Option<&str>) -> bool {
        at.and_then(iso_ms).is_some_and(|at| {
            let mut spans = self.0.iter();
            spans.any(|(from, to)| (from - SLACK_MS..=to + SLACK_MS).contains(&at))
        })
    }
}

/// What a session's transcript gives its chat, oldest first, a hosted time's left out.
#[derive(Clone, Default)]
pub struct History {
    pub items: Vec<Value>,
    /// When the oldest message read was written, while older ones are left out.
    pub since: Option<String>,
}

/// The journal's `items` and what the transcript has beside them, by time; one still going is last.
pub fn beside(history: &History, items: Vec<Value>) -> Vec<Value> {
    let since = history.since.as_deref().and_then(iso_ms);
    let read = |item: &Value| !matches!((since, time(item)), (Some(since), Some(at)) if at < since - SLACK_MS);
    let items = items.into_iter().filter(read);
    let mut all: Vec<Value> = history.items.iter().cloned().chain(items).collect();
    all.sort_by_key(|item| time(item).unwrap_or(i64::MAX));
    all
}

/// near: either stamp unknown, or within five seconds; `None` when one does not read here.
fn near(a: &Value, b: &Value) -> Option<bool> {
    let (Some(a), Some(b)) = (
        a.as_str().filter(|s| !s.is_empty()),
        b.as_str().filter(|s| !s.is_empty()),
    ) else {
        return Some(true);
    };
    Some(
        (crate::shared::formats::schema::iso_ms(a)? - crate::shared::formats::schema::iso_ms(b)?)
            .abs()
            <= SLACK_MS,
    )
}

/// same: a run's id or a shared step, else who said what, within moments.
fn same(a: &Value, b: &Value) -> Option<bool> {
    if a["from"] != b["from"] {
        return Some(false);
    }
    if a["from"] == "steps" {
        let ids = |v: &Value| -> Vec<Value> {
            v["steps"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| s["id"].clone())
                .collect()
        };
        let theirs = ids(b);
        let thought = &a["steps"][0]["thinking"];
        return Some(
            a["id"] == b["id"]
                || ids(a).iter().any(|i| theirs.contains(i))
                || (thought.is_string()
                    && *thought == b["steps"][0]["thinking"]
                    && near(&a["at"], &b["at"])?),
        );
    }
    if a["text"] != b["text"] {
        return Some(false);
    }
    near(&a["at"], &b["at"])
}

/// `history` with each of `items` (oldest first) before the first message later than it: Claude's
/// transcript has no `/model` picked in the app, whose row is then from before its newest messages.
fn placed(mut history: Vec<Value>, items: Vec<Value>) -> Vec<Value> {
    for item in items {
        let later =
            time(&item).and_then(|at| history.iter().position(|h| time(h).is_some_and(|t| t > at)));
        history.insert(later.unwrap_or(history.len()), item);
    }
    history
}

/// The commands that end `before`, what the stream had before the transcript's first message: a
/// `/model` picked before anything was said is in no transcript.
fn picked(before: &[Value]) -> &[Value] {
    let said = before.iter().rposition(|item| item["from"] != "command");
    &before[said.map_or(0, |at| at + 1)..]
}

/// Keep the journal ids and live timing across reconnects. A native command may have
/// output the host never received, and an older journal can have fewer tool calls.
fn reconcile(history: &mut [Value], live: &[Value]) {
    for (old, new) in history.iter_mut().zip(live) {
        old["id"] = new["id"].clone();
        for key in ["sendId", "forkPoint"] {
            if let Some(v) = new.get(key) {
                old[key] = v.clone();
            }
        }
        if let Some(footer) = new["footer"].as_object() {
            for (key, value) in footer {
                old["footer"][key] = value.clone();
            }
        }
        if old["from"] == "steps" {
            let steps = old["steps"].as_array_mut().unwrap();
            let mut matched = vec![false; steps.len()];
            for step in new["steps"].as_array().into_iter().flatten() {
                let found = steps.iter_mut().enumerate().find(|(i, s)| {
                    !matched[*i]
                        && (s["id"] == step["id"]
                            || (step["thinking"].is_string() && step["thinking"] == s["thinking"]))
                });
                if let Some((i, s)) = found {
                    matched[i] = true;
                    if step["status"] != "running" || s["status"] == "running" {
                        let mut replacement = step.clone();
                        for key in ["workers", "output", "input"] {
                            if replacement.get(key).is_none()
                                && let Some(data) = s.get(key)
                            {
                                replacement[key] = data.clone();
                            }
                        }
                        *s = replacement;
                    }
                } else {
                    steps.push(step.clone());
                    matched.push(true);
                }
            }
            if steps.len() == new["steps"].as_array().map_or(0, Vec::len) {
                old["text"] = new["text"].clone();
                old["at"] = new["at"].clone();
                if new.get("edits").is_some() {
                    old["edits"] = new["edits"].clone();
                }
            }
        }
    }
}

/// mergeChat: Claude's transcript's chat with the stream's items it does not have, kept once where
/// they overlap longest.
pub fn merge(mut history: Vec<Value>, live: Vec<Value>) -> Option<Vec<Value>> {
    if live.is_empty() {
        return Some(history);
    }
    let matches = |at: usize, from: usize, length: usize| -> Option<bool> {
        for i in 0..length {
            if !same(&history[at + i], &live[from + i])? {
                return Some(false);
            }
        }
        Some(true)
    };
    for start in 0..history.len() {
        let overlap = live.len().min(history.len() - start);
        if matches(start, 0, overlap)? {
            reconcile(&mut history[start..], &live[..overlap]);
            return Some(placed(history, live[overlap..].to_vec()));
        }
    }
    if !history.is_empty() {
        for from in 1..live.len() {
            let overlap = history.len().min(live.len() - from);
            if matches(0, from, overlap)? {
                let mut kept = picked(&live[..from]).to_vec();
                kept.extend_from_slice(&live[from + overlap..]);
                reconcile(&mut history, &live[from..from + overlap]);
                return Some(placed(history, kept));
            }
        }
    }
    let since = history
        .first()
        .and_then(|h| h["at"].as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let before = |item: &Value| {
        let at = item["at"].as_str().filter(|s| !s.is_empty());
        matches!((since.as_deref(), at), (Some(s), Some(a)) if crate::shared::text::collate::js_cmp(a, s).is_lt())
    };
    let first = live.iter().position(|item| !before(item));
    let first = first.unwrap_or(live.len());
    let mut kept = picked(&live[..first]).to_vec();
    let mut matched = vec![false; history.len()];
    for item in &live[first..] {
        let mut had = false;
        for (i, h) in history.iter_mut().enumerate() {
            if !matched[i] && same(h, item)? {
                matched[i] = true;
                reconcile(std::slice::from_mut(h), std::slice::from_ref(item));
                had = true;
                break;
            }
        }
        if !before(item) && !had {
            kept.push(item.clone());
        }
    }
    Some(placed(history, kept))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn said(text: &str, from: &str, at: &str) -> Value {
        json!({"id": text, "at": format!("2026-12-01T{at}.000Z"), "text": text, "from": from})
    }

    fn texts(items: &[Value]) -> Vec<&str> {
        items.iter().map(|i| i["text"].as_str().unwrap()).collect()
    }

    #[test]
    fn a_host_ran_from_each_start_to_its_last_event() {
        let init = r#"{"type":"system","subtype":"init"}"#;
        let codex = r#"{"id":"initialize#1","result":{}}"#;
        let hosted = Hosted::of(
            [
                ("2026-12-01T10:00:00.000Z", init),
                ("2026-12-01T10:01:00.000Z", "{}"),
                ("2026-12-01T12:00:00.000Z", codex),
            ]
            .into_iter(),
        );
        let covers = |at: &str| hosted.covers(Some(&format!("2026-12-01T{at}Z")));
        assert!(covers("10:00:30") && covers("10:01:04") && covers("11:59:58"));
        assert!(!covers("09:59:00") && !covers("11:00:00") && !hosted.covers(None));
    }

    #[test]
    fn what_a_terminal_had_goes_around_what_a_host_did() {
        let history = History {
            items: vec![
                said("typed", "you", "09:00:00"),
                said("later", "you", "11:00:00"),
            ],
            since: Some("2026-12-01T09:00:00.000Z".into()),
        };
        let running = json!({"id": "r", "at": null, "text": "running", "from": "steps"});
        let items = vec![
            said("too old", "agent", "08:00:00"),
            said("hosted", "agent", "10:00:00"),
            running,
        ];
        let all = beside(&history, items);
        assert_eq!(texts(&all), ["typed", "hosted", "later", "running"]);
    }

    #[test]
    fn a_command_only_the_journal_has_keeps_its_place() {
        let history = vec![
            said("one", "agent", "00:00:00"),
            said("two", "agent", "00:10:00"),
        ];
        let live = vec![
            said("/model tern", "command", "00:05:00"),
            said("two", "agent", "00:10:00"),
            said("/effort low", "command", "00:11:00"),
        ];
        let merged = merge(history, live).unwrap();
        assert_eq!(texts(&merged), ["one", "/model tern", "two", "/effort low"]);
    }

    #[test]
    fn a_command_picked_before_the_first_message_keeps_its_place() {
        let (hi, hello) = (
            said("hi", "you", "00:02:00"),
            said("hello", "agent", "00:03:00"),
        );
        let model = said("/model tern", "command", "00:01:00");
        let effort = said("/effort low", "command", "00:02:30");
        let history = vec![hi.clone(), hello.clone()];
        let live = vec![model.clone(), hi.clone(), hello.clone()];
        let merged = merge(history.clone(), live).unwrap();
        assert_eq!(texts(&merged), ["/model tern", "hi", "hello"]);
        // One more in between, so the two overlap nowhere; what an earlier conversation said stays out.
        let old = said("old", "you", "00:00:30");
        let merged = merge(history, vec![old, model, hi, effort, hello]).unwrap();
        assert_eq!(
            texts(&merged),
            ["/model tern", "hi", "/effort low", "hello"]
        );
    }

    #[test]
    fn a_message_sent_mid_turn_is_there_once() {
        let mid = said("and the note", "you", "00:01:00");
        let (first, last) = (
            said("one", "agent", "00:00:00"),
            said("two", "agent", "00:02:00"),
        );
        let live = vec![
            mid.clone(),
            said("other", "agent", "00:01:30"),
            last.clone(),
            said("three", "agent", "00:09:00"),
        ];
        let merged = merge(vec![first, mid, last], live).unwrap();
        assert_eq!(
            texts(&merged),
            ["one", "and the note", "other", "two", "three"]
        );
    }

    #[test]
    fn merges_past_the_overlap() {
        let m = |text: &str| said(text, "agent", "00:00:00");
        let merged = merge(vec![m("a"), m("b")], vec![m("b"), m("c")]).unwrap();
        assert_eq!(texts(&merged), ["a", "b", "c"]);
    }
}
