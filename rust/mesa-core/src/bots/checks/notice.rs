//! The Inbox notices of a bot's monitor checks: each that found something, and the first of those in a
//! row that failed or could not read a source. A healthy check has none.

use serde_json::Value;

use crate::bots::crew;
use crate::notifications::items::{automation_item, of_bot};
use crate::notifications::muted::{FAILED, NEEDS_YOU};

pub(crate) fn items(records: &[Value]) -> Vec<Value> {
    let mut items = Vec::new();
    for check in records
        .iter()
        .filter(|r| crew::is_check(r) && r["checked"].is_object())
    {
        let (checked, of) = (&check["checked"], &check["automation"]);
        let bot = check["bot"].as_str().unwrap_or_default();
        let rule = of["rule"].as_str().unwrap_or_default();
        let mut add = |what: &str, title: String, detail: &Value, tells: &str| {
            let run = of["run"].as_str().unwrap_or_default();
            let print = format!("check-{what}:{run}");
            let mut item = automation_item(&checked["at"], title, detail.clone(), print, "session");
            item["session"] = check["id"].clone();
            item["target"]["id"] = check["id"].clone();
            items.push(of_bot(item, &check["bot"], tells));
        };
        if checked["found"] == true {
            add(
                "found",
                format!("{bot} found something in {rule}"),
                &checked["text"],
                NEEDS_YOU,
            );
        }
        // Kept on the check since its dispatch: the one before it can be deleted.
        if of["troubled"] == true {
            continue;
        }
        if let Some(blocked) = checked.get("blocked") {
            add(
                "blocked",
                format!("{bot} could not read a source in {rule}"),
                blocked,
                FAILED,
            );
        } else if checked["failed"] == true {
            add(
                "failed",
                format!("{bot}'s check {rule} failed"),
                &checked["text"],
                FAILED,
            );
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn trouble_is_told_once_until_a_check_works_again() {
        let check = |run: &str, troubled: bool, more: Value| {
            let mut checked =
                json!({"at": format!("2026-12-01T10:0{run}:00.000Z"), "text": "Read it"});
            checked
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            let mut of = json!({"rule": "tides", "run": run});
            if troubled {
                of["troubled"] = json!(true);
            }
            json!({"id": format!("check00{run}"), "bot": "scout", "checked": checked, "automation": of})
        };
        let all = [
            check("1", false, json!({"blocked": "Jenkins: sign in"})),
            check(
                "2",
                true,
                json!({"blocked": "Jenkins: sign in", "found": true}),
            ),
            check("3", true, json!({})),
            check("4", false, json!({"failed": true})),
        ];
        let told = |all: &[Value]| -> Vec<String> {
            let prints = items(all).into_iter();
            prints
                .map(|i| i["fingerprint"].as_str().unwrap().to_owned())
                .collect()
        };
        assert_eq!(
            told(&all),
            ["check-blocked:1", "check-found:2", "check-failed:4"]
        );
        // The first of the trouble deleted, the next is not told as new.
        assert_eq!(told(&all[1..]), ["check-found:2", "check-failed:4"]);
    }
}
