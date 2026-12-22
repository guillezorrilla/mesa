//! Work due at a turn's end: a Vault capture (vault/capture/trigger.ts `due`, started by
//! vault/capture/start.rs) and a session queued after this one; and whether a reply calls the work done.

use std::path::Path;

use serde_json::Value;

use crate::hooks::command::Record;
use crate::sessions::record::store::GENERAL_PROJECT;

/// vault/capture/trigger.ts `due`: capture on with a laid-out vault, an interactive
/// agent's session on a project, last captured (else started) at least 20 minutes ago, with a
/// conversation (`hasConversation`).
pub(crate) fn capture_due(config: &Option<Value>, s: &Record, events: &Path) -> Option<bool> {
    let Some(config) = config else {
        return Some(false);
    };
    if config["vaultCapture"] != true {
        return Some(false);
    }
    let vault = config["vault"].as_str()?;
    if !Path::new(vault).join("log.md").exists() {
        return Some(false);
    }
    if s["kind"] != "interactive" || s["project"] == GENERAL_PROJECT {
        return Some(false);
    }
    if crate::agents::command::binary(s["agent"].as_str()?).is_none() {
        return Some(false);
    }
    let since = s["capture"]["at"].as_str().or(s["startedAt"].as_str())?;
    let since = crate::shared::schema::iso_ms(since)?;
    if crate::shared::state::now_ms() - since < 20 * 60 * 1000 {
        return Some(false);
    }
    let goal = s["goal"]
        .as_str()
        .is_some_and(|g| !crate::shared::schema::js_trim(g).is_empty());
    let sent = s["events"]
        .as_array()
        .is_some_and(|e| e.iter().any(|e| e["type"] == "send"));
    let prompted = || -> Option<bool> {
        let logged = crate::hooks::events::read(events, s["id"].as_str()?)?;
        Some(logged.iter().any(|e| e["event"] == "UserPromptSubmit"))
    };
    if !goal && !sent && !prompted()? {
        return Some(false);
    }
    let Some(asid) = s["agentSessionId"].as_str().filter(|a| !a.is_empty()) else {
        return Some(false);
    };
    Some(crate::usage::readers::transcript(s["agent"].as_str()?, asid)?.is_some())
}

/// done-check.ts `claimsDone`: whether a turn's last reply calls the work done (one of DONE's
/// English words, ASCII case-insensitive, between word boundaries); a question does not.
pub(crate) fn claims_done(reply: &str) -> bool {
    const DONE: [&str; 11] = [
        "done",
        "fixed",
        "finished",
        "complete",
        "completed",
        "implemented",
        "resolved",
        "passes",
        "passing",
        "merged",
        "shipped",
    ];
    let lower = reply.to_ascii_lowercase();
    let b = lower.as_bytes();
    let word = |i: usize| {
        b.get(i)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
    };
    let found = (0..b.len()).any(|i| {
        (i == 0 || !word(i - 1))
            && DONE
                .iter()
                .any(|w| b[i..].starts_with(w.as_bytes()) && !word(i + w.len()))
            && !negated(&lower[..i])
    });
    found && !asks_person(reply)
}

/// Whether a turn's last reply leaves the person a question: a question mark that ends a word (so
/// a link's `?a=1` is none) in its last two lines with words, or in the list among or after them
/// ("Which one?", its options, "I would take A.").
pub(crate) fn asks_person(reply: &str) -> bool {
    let closing = |c: char| "*_`)]\"'\u{201d}\u{2019}.!".contains(c);
    let asks = |line: &str| {
        line.split_whitespace()
            .any(|word| word.trim_end_matches(closing).ends_with('?'))
    };
    let listed = |line: &str| {
        let mark = line.split_whitespace().next().unwrap_or_default();
        matches!(mark, "-" | "*" | "+")
            || mark
                .strip_suffix(['.', ')'])
                .is_some_and(|n| n.len() <= 2 && n.chars().all(|c| c.is_ascii_alphanumeric()))
    };
    let mut said = 0;
    for line in reply.lines().rev() {
        if !line.contains(char::is_alphanumeric) {
            continue;
        }
        if asks(line) {
            return true;
        }
        said += usize::from(!listed(line));
        if said == 2 {
            return false;
        }
    }
    false
}

/// Whether one of the two words before a DONE word, in its clause, negates it: "isn't done",
/// "not yet done", "nothing is done yet".
fn negated(before: &str) -> bool {
    const NOT: [&str; 9] = [
        "not", "isnt", "arent", "wasnt", "werent", "no", "nothing", "never", "nor",
    ];
    let before = before.replace('\u{2019}', "'");
    let clause = before.rsplit([',', '.', ';', ':', '!', '?']).next();
    let words = clause.unwrap_or_default().split_whitespace().rev().take(2);
    words
        .map(|w| w.trim_matches(|c: char| !c.is_ascii_alphanumeric()))
        .any(|w| w.ends_with("n't") || NOT.contains(&w.replace('\'', "").as_str()))
}

/// dueToStart over store.list(): whether a queued session waits on `id`, unclaimed or its claim
/// 30 s old (sessions/start/queue_start.rs starts them); a record that does not read fails the list.
pub(crate) fn queued_after(dir: &Path, id: &str) -> Option<bool> {
    let (records, unreadable) = crate::sessions::record::store::scan(dir)?;
    if unreadable > 0 {
        return None;
    }
    let now = crate::shared::state::now_ms();
    for r in records.into_iter().map(Value::Object) {
        let startable = r["lastState"]["state"] == "queued"
            && r.get("pending").is_some()
            && match r["pending"]["claimedAt"].as_str() {
                None => true,
                Some(at) => now - crate::shared::schema::iso_ms(at)? >= 30_000,
            };
        if r["after"] == id && startable {
            return Some(true);
        }
    }
    Some(false)
}

#[cfg(test)]
mod tests {
    use super::{asks_person, claims_done};

    #[test]
    fn a_question_to_the_person_ends_the_reply() {
        assert!(asks_person("Two ways.\n\n**Shall we go with A?**\n"));
        assert!(asks_person("Shall we go with A? I would."));
        assert!(asks_person("Merge it (or wait?)\n---\n"));
        assert!(asks_person(
            "Which one?\n\n1. A\n2. B\n- both\n\nI would take A."
        ));
        assert!(asks_person("Shall we go with A?\n\nI'll wait for your go."));
        assert!(!asks_person(
            "Why did it fail? A stale lock.\n\nFixed.\n\nMerged."
        ));
        assert!(!asks_person("See https://example.com/tides?day=1"));
        assert!(!asks_person(""));
    }

    #[test]
    fn a_done_claim_is_a_whole_word_and_no_question() {
        assert!(claims_done("All tests PASS; Done."));
        assert!(claims_done("completed_ no, completed it"));
        assert!(!claims_done("undone work, prefixed"));
        assert!(!claims_done("Is it done? "));
        assert!(!claims_done("Here is the plan."));
    }

    #[test]
    fn a_negated_done_word_is_no_claim() {
        for said in [
            "It isn't done yet.",
            "Nothing is done yet.",
            "The tests are not passing.",
            "It's not yet done.",
            "This wasnt finished",
            "I haven't completed it",
            "Never merged.",
            "No, not done.",
            "It isn\u{2019}t done",
        ] {
            assert!(!claims_done(said), "{said}");
        }
        assert!(claims_done("Not a problem: it is done."));
        assert!(claims_done("Nothing broke, all done."));
    }
}
