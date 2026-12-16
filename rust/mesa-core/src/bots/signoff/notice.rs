//! The Inbox's notice of each pull request a lead signed off or brings to the person.

use serde_json::{Value, json};

use crate::bots::signoff::store;
use crate::cli::dispatch::Call;

/// How long one stays in the Inbox.
const DAYS: i64 = 7;

/// One item per pull request whose newest record is the person's to act on.
pub(crate) fn items(call: &Call) -> Vec<Value> {
    // A file that does not read loses the Inbox only these: mesa bots signoffs says why.
    let all = store::list_all(call).unwrap_or_default();
    if all.is_empty() {
        return Vec::new();
    }
    let bots = crate::bots::store::list(call).unwrap_or_default();
    let since = crate::shared::state::now_ms() - DAYS * 24 * 3_600_000;
    let item = |signoff: &Value| {
        let project = signoff["project"].as_str()?;
        let newest = store::last(&all, project, signoff["pr"].as_f64()?)?;
        let at = crate::shared::schema::iso_ms(signoff["at"].as_str()?)?;
        if newest["id"] != signoff["id"] || at < since {
            return None;
        }
        let said = match signoff["state"].as_str()? {
            "signed-off" => "is signed off",
            "needs-you" => "needs you",
            _ => return None,
        };
        let lead = bots.iter().find(|bot| bot["id"] == signoff["lead"]);
        let lead = lead.and_then(|bot| bot["name"].as_str()).unwrap_or("Mesa");
        let title = format!(
            "PR #{} {said}: {}",
            signoff["pr"],
            signoff["title"].as_str()?
        );
        let forced = signoff["forced"].as_array().into_iter().flatten();
        let mut why: Vec<&str> = forced.filter_map(Value::as_str).collect();
        why.extend(signoff["reason"].as_str());
        Some(json!({
            "session": "",
            "at": signoff["at"],
            "kind": "automation",
            "title": title.chars().take(200).collect::<String>(),
            "detail": format!("{lead}: {}. {}", why.join("; ").trim_end_matches('.'), signoff["url"].as_str()?),
            "fingerprint": format!("signoff:{}", signoff["id"].as_str()?),
            "target": {"kind": "inbox"},
        }))
    };
    all.iter().filter_map(item).collect()
}
