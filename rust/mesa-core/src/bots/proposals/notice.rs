//! The Inbox's notice of each proposal that waits for the person.

use serde_json::{Value, json};

use crate::bots::crew::Crew;
use crate::bots::proposals::{kinds, store as proposals};
use crate::bots::store;
use crate::cli::dispatch::Call;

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
        let bot = bots.iter().find(|b| b["id"] == proposal["bot"])?["name"].as_str()?;
        let home = crew.home(bot).and_then(|home| home["id"].as_str());
        let id = proposal["id"].as_str()?;
        let title = format!("{bot} proposes {}", kinds::summary(proposal));
        Some(json!({
            "session": home.unwrap_or_default(),
            "at": proposal["at"],
            "kind": "automation",
            "title": title.chars().take(200).collect::<String>(),
            "detail": format!(
                "{} Answer {id} with mesa bots apply or mesa bots decline.",
                proposal["reason"].as_str()?
            ),
            "fingerprint": format!("proposal:{id}"),
            "target": match home {
                Some(id) => json!({"kind": "session", "id": id}),
                None => json!({"kind": "inbox"}),
            },
        }))
    };
    open.iter().filter_map(item).collect()
}
