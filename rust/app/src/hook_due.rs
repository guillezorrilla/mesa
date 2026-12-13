//! Work due at a turn's end that is the original's: a Vault capture (vault/capture/trigger.ts
//! `due`), child reports held for a parent, and a session queued after this one.

use std::path::Path;

use serde_json::Value;

use crate::hook::Record;
use crate::records::GENERAL_PROJECT;

/// vault/capture/trigger.ts `due`: capture on with a laid-out vault, an interactive Claude Code or
/// Codex session on a project, last captured (else started) at least 20 minutes ago, with a
/// conversation (`hasConversation`). One whose agent's transcript is on this machine may start a
/// capture run, which is the original's; with none, claimCapture refuses it and nothing is written.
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
    if s["agent"] != "claude" && s["agent"] != "codex" {
        return Some(false);
    }
    let since = s["capture"]["at"].as_str().or(s["startedAt"].as_str())?;
    let since = crate::schema::iso_ms(since)?;
    if crate::state::now_ms() - since < 20 * 60 * 1000 {
        return Some(false);
    }
    let goal = s["goal"]
        .as_str()
        .is_some_and(|g| !crate::schema::js_trim(g).is_empty());
    let sent = s["events"]
        .as_array()
        .is_some_and(|e| e.iter().any(|e| e["type"] == "send"));
    let prompted = || -> Option<bool> {
        let logged = crate::hook_events::read(events, s["id"].as_str()?)?;
        Some(logged.iter().any(|e| e["event"] == "UserPromptSubmit"))
    };
    if !goal && !sent && !prompted()? {
        return Some(false);
    }
    let Some(asid) = s["agentSessionId"].as_str().filter(|a| !a.is_empty()) else {
        return Some(false);
    };
    Some(crate::usage_readers::transcript(s["agent"].as_str()?, asid)?.is_some())
}

/// Whether `parent` has children reporting to it now (reportingRecords): its reports are the
/// original's to collect.
pub(crate) fn reports_pending(dir: &Path, parent: &str) -> Option<bool> {
    let records: Vec<Value> = crate::records::readable(dir)?
        .into_iter()
        .map(Value::Object)
        .collect();
    Some(
        crate::board_look::parents_now(&records)
            .iter()
            .any(|(_, now)| now.as_deref() == Some(parent)),
    )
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
    });
    found && !crate::schema::js_trim(reply).ends_with('?')
}

/// dueToStart over store.list(): a queued session waiting on `id`, unclaimed or its claim 30 s
/// old, which startQueued starts (the original's); a record that does not read fails the list.
pub(crate) fn queued_after(dir: &Path, id: &str) -> Option<bool> {
    let (records, unreadable) = crate::records::scan(dir)?;
    if unreadable > 0 {
        return None;
    }
    let now = crate::state::now_ms();
    for r in records.into_iter().map(Value::Object) {
        let startable = r["lastState"]["state"] == "queued"
            && r.get("pending").is_some()
            && match r["pending"]["claimedAt"].as_str() {
                None => true,
                Some(at) => now - crate::schema::iso_ms(at)? >= 30_000,
            };
        if r["after"] == id && startable {
            return Some(true);
        }
    }
    Some(false)
}

#[cfg(test)]
mod tests {
    use super::claims_done;

    #[test]
    fn a_done_claim_is_a_whole_word_and_no_question() {
        assert!(claims_done("All tests PASS; Done."));
        assert!(claims_done("completed_ no, completed it"));
        assert!(!claims_done("undone work, prefixed"));
        assert!(!claims_done("Is it done? "));
        assert!(!claims_done("Here is the plan."));
    }
}
