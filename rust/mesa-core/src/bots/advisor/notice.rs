//! The Inbox's notice of each pull request an advisor signed off, and of all it leaves to the person.

use serde_json::{Value, json};

use crate::bots::advisor::store;
use crate::cli::dispatch::Call;

/// How long one stays in the Inbox.
const DAYS: i64 = 7;

/// One item per question, plan and pull request that is the person's to act on.
pub(crate) fn items(call: &Call) -> Vec<Value> {
    crate::bots::advisor::pass::overdue(call);
    // A file that does not read loses the Inbox only these: mesa advisor log says why.
    let all = store::list_all(call).unwrap_or_default();
    if all.is_empty() {
        return Vec::new();
    }
    let bots = crate::bots::store::list(call).unwrap_or_default();
    let since = crate::shared::state::now_ms() - DAYS * 24 * 3_600_000;
    let name = |entry: &Value| {
        let advisor = bots.iter().find(|bot| bot["id"] == entry["advisor"]);
        let name = advisor.and_then(|bot| bot["name"].as_str());
        name.unwrap_or("Mesa").to_owned()
    };
    let asked = |entry: &Value| {
        if !store::needs_person(entry) {
            return None;
        }
        let author = &entry["author"];
        let who = author["bot"].as_str().or(author["session"].as_str())?;
        let what = match entry["kind"].as_str()? {
            store::PLAN => format!("{who} needs a go for its plan"),
            _ => format!("{who} asks: {}", entry["text"].as_str()?),
        };
        let recommends = entry["recommendation"].as_str();
        let recommends = recommends
            .map(|r| format!("recommends {r}. "))
            .unwrap_or_default();
        let reason = entry["reason"].as_str().unwrap_or_default();
        Some(json!({
            "session": "",
            "at": entry["at"],
            "kind": "automation",
            "title": crate::vault::daily::one_line(&what).chars().take(200).collect::<String>(),
            "detail": format!("{}: {recommends}{reason}", name(entry)),
            "fingerprint": format!("advisor:{}", entry["id"].as_str()?),
            "target": {"kind": "inbox"},
        }))
    };
    let item = |review: &Value| {
        if review["kind"] != store::PULL {
            return asked(review);
        }
        let project = review["project"].as_str()?;
        let newest = store::last(&all, project, review["pr"].as_f64()?)?;
        let at = crate::shared::schema::iso_ms(review["at"].as_str()?)?;
        if newest["id"] != review["id"] || at < since {
            return None;
        }
        if review.get("person").is_some() {
            return None;
        }
        let said = match review["state"].as_str()? {
            "signed-off" => "is signed off",
            "needs-you" => "needs you",
            _ => return None,
        };
        let advisor = name(review);
        let title = format!("PR #{} {said}: {}", review["pr"], review["title"].as_str()?);
        let forced = review["forced"].as_array().into_iter().flatten();
        let mut why: Vec<&str> = forced.filter_map(Value::as_str).collect();
        why.extend(review["reason"].as_str());
        Some(json!({
            "session": "",
            "at": review["at"],
            "kind": "automation",
            "title": title.chars().take(200).collect::<String>(),
            "detail": format!("{advisor}: {}. {}", why.join("; ").trim_end_matches('.'), review["url"].as_str()?),
            "fingerprint": format!("advisor:{}", review["id"].as_str()?),
            "target": {"kind": "inbox"},
        }))
    };
    all.iter().filter_map(item).collect()
}
