//! A call that types or starts something, done once however often the phone asks it: a phone whose
//! connection dropped cannot know whether the Mac did it, so it asks again with the same key.

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::shared::state::{Change, change_json, now_iso};

/// The calls remembered, the newest. The broker drops a message after 7 days.
const KEPT: usize = 200;

/// A repeat waits here for the first to end.
// shortcut: one at a time for the whole listener, so a comment waits while a chat starts; a lock a
// key when people feel it.
static ONE: Mutex<()> = Mutex::new(());

/// `act`, unless a call with `key` was begun before: then what came of that one, or that nobody
/// knows when Mesa stopped in the middle of it.
pub(super) fn once(
    call: &Call,
    key: &str,
    act: impl FnOnce() -> Result<Value, String>,
) -> Result<Value, String> {
    let root = crate::profile::context::path(call, "root").ok_or("no profile")?;
    at(&Path::new(&root).join("phone-once.json"), key, act)
}

fn at(
    file: &Path,
    key: &str,
    act: impl FnOnce() -> Result<Value, String>,
) -> Result<Value, String> {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let unkept = || "Mesa could not note this on the Mac, so nothing was sent".to_owned();
    if let Some(before) = begin(file, key).ok_or_else(unkept)? {
        return match (before.get("result"), before["error"].as_str()) {
            (Some(result), _) => Ok(result.clone()),
            (_, Some(error)) => Err(error.to_owned()),
            _ => Ok(json!({"status": "uncertain",
                "reason": "Mesa stopped on the Mac while it did this. Check there before you send it again."})),
        };
    }
    let done = act();
    let (field, value) = match &done {
        Ok(result) => ("result", result.clone()),
        Err(error) => ("error", json!(error)),
    };
    // Not written, a repeat reads as uncertain, which is no second send.
    let _ = change_json::<(), ()>(file, |all| {
        let mut all = all.cloned().unwrap_or_else(|| json!([]));
        let own = all.as_array_mut().into_iter().flatten();
        for entry in own.filter(|e| e["key"] == key) {
            entry[field] = value.clone();
        }
        Change::Next(all, ())
    });
    done
}

/// Notes `key` as begun, or gives what is noted of it already; `None` when it cannot be written.
fn begin(file: &Path, key: &str) -> Option<Option<Value>> {
    change_json::<_, ()>(file, |all| {
        let mut all = all.and_then(Value::as_array).cloned().unwrap_or_default();
        let found = all.iter().find(|e| e["key"] == key).cloned();
        if found.is_none() {
            all.push(json!({"key": key, "at": now_iso()}));
            all.drain(..all.len().saturating_sub(KEPT));
        }
        Change::Next(all.into(), found)
    })?
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_acts_once_and_a_call_cut_short_is_not_done_again() {
        let dir = std::env::temp_dir().join(format!("mesa-once-{}", std::process::id()));
        let file = dir.join("phone-once.json");
        let mut acts = 0;
        for _ in 0..2 {
            let said = at(&file, "a", || {
                acts += 1;
                Ok(json!({"status": "sent"}))
            });
            assert_eq!(said, Ok(json!({"status": "sent"})));
        }
        assert_eq!(acts, 1);
        assert_eq!(
            at(&file, "b", || Err("closed".into())),
            Err("closed".into())
        );
        assert_eq!(at(&file, "b", || panic!("again")), Err("closed".into()));
        begin(&file, "cut");
        let said = at(&file, "cut", || panic!("again")).unwrap();
        assert_eq!(said["status"], "uncertain");
        for n in 0..KEPT {
            begin(&file, &n.to_string());
        }
        assert_eq!(begin(&file, "a"), Some(None), "the oldest are forgotten");
        let _ = std::fs::remove_dir_all(dir);
    }
}
