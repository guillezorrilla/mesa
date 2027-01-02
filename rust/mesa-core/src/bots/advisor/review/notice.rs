//! The Inbox's notice of each pull request an advisor signed off, and of all it leaves to the person.

use serde_json::{Value, json};

use crate::bots::advisor::{overdue, store};
use crate::bots::store as bots;
use crate::cli::dispatch::Call;
use crate::notifications::items::{automation_item, of_bot, title};
use crate::notifications::muted::{FINISHED, NEEDS_YOU};

/// How long one stays in the Inbox.
const DAYS: i64 = 7;

/// One item per question, plan and pull request that is the person's to act on.
pub(crate) fn items(call: &Call) -> Vec<Value> {
    overdue::pass_on(call);
    // A file that does not read loses the Inbox only these: mesa advisor log says why.
    let all = store::list_all(call).unwrap_or_default();
    if all.is_empty() {
        return Vec::new();
    }
    let bots = bots::list(call).unwrap_or_default();
    let since = crate::shared::state::now_ms() - DAYS * 24 * 3_600_000;
    let item = |entry: &Value| {
        let advisor = bots::by_id(&bots, &entry["advisor"]);
        let name = advisor.map_or(&Value::Null, |bot| &bot["name"]);
        let advisor = name.as_str().unwrap_or("Mesa");
        let item = match entry["kind"] == store::PULL {
            true => of_pull(&all, entry, advisor, since),
            false => asked(entry, advisor),
        };
        let tells = match entry["state"] == "signed-off" {
            true => FINISHED,
            false => NEEDS_YOU,
        };
        Some(of_bot(item?, name, tells))
    };
    all.iter().filter_map(item).collect()
}

/// The notice of a question or a plan `advisor` left to the person.
fn asked(entry: &Value, advisor: &str) -> Option<Value> {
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
    Some(automation_item(
        &entry["at"],
        title(&crate::shared::text::one_line::one_line(&what)),
        json!(format!("{advisor}: {recommends}{reason}")),
        format!("advisor:{}", entry["id"].as_str()?),
        "inbox",
    ))
}

/// The notice of the verdict `review` of `advisor`, while it is the newest of `all` on its pull request
/// and was given after `since`.
fn of_pull(all: &[Value], review: &Value, advisor: &str, since: i64) -> Option<Value> {
    let project = review["project"].as_str()?;
    let newest = store::last(all, project, review["pr"].as_f64()?)?;
    let at = crate::shared::formats::schema::iso_ms(review["at"].as_str()?)?;
    if newest["id"] != review["id"] || at < since || review.get("person").is_some() {
        return None;
    }
    let said = match review["state"].as_str()? {
        "signed-off" => "is signed off",
        "needs-you" => "needs you",
        _ => return None,
    };
    let named = format!("PR #{} {said}: {}", review["pr"], review["title"].as_str()?);
    let why = store::why(review).join("; ");
    Some(automation_item(
        &review["at"],
        title(&named),
        json!(format!(
            "{advisor}: {}. {}",
            why.trim_end_matches('.'),
            review["url"].as_str()?
        )),
        format!("advisor:{}", review["id"].as_str()?),
        "inbox",
    ))
}
