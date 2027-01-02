//! The Inbox's notice of each proposal that waits for the person.

use serde_json::{Value, json};

use crate::bots::crew::Crew;
use crate::bots::proposals::store as proposals;
use crate::bots::proposals::summary::summary;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::notifications::items::{automation_item, of_bot, title};
use crate::notifications::muted::NEEDS_YOU;

/// One item per open proposal, on its bot's Home when it has one.
pub(crate) fn items(call: &Call) -> Vec<Value> {
    // A proposals file that does not read loses the Inbox only these: mesa bots proposals says why.
    let open = proposals::open(call).unwrap_or_default();
    if open.is_empty() {
        return Vec::new();
    }
    let (Ok(bots), Ok(crew)) = (store::list(call), Crew::load(call)) else {
        return Vec::new();
    };
    let item = |proposal: &Value| {
        let bot = store::by_id(&bots, &proposal["bot"])?["name"].as_str()?;
        let home = crew.home(bot).and_then(|home| home["id"].as_str());
        let id = proposal["id"].as_str()?;
        let mut item = automation_item(
            &proposal["at"],
            title(&format!("{bot} proposes {}", summary(proposal))),
            json!(format!(
                "{} Answer {id} with mesa bots apply or mesa bots decline.",
                proposal["reason"].as_str()?
            )),
            format!("proposal:{id}"),
            "inbox",
        );
        if let Some(home) = home {
            item["session"] = json!(home);
            item["target"] = json!({"kind": "session", "id": home});
        }
        Some(of_bot(item, &json!(bot), NEEDS_YOU))
    };
    open.iter().filter_map(item).collect()
}
