//! Who may ask: each mention decided here, on the Mac, before its text goes anywhere (ADR-0040).

use std::path::Path;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::state;
use crate::slack::names::{escaped, name};
use crate::slack::{api, mentions, settings, tokens};

/// One note and one notice per author in this long.
const TOLD_MS: i64 = 60 * 60 * 1000;

#[derive(Debug, PartialEq)]
enum Verdict {
    Accepted(&'static str),
    /// Not a person's.
    Ignored(&'static str),
    Refused(&'static str),
    /// Refused, and neither its author nor the person is told.
    Quietly(&'static str),
}

/// What `mention` gets under the settings `slack`. Only its author's member id and team count.
fn verdict(slack: &Value, mention: &Value) -> Verdict {
    let user = mention["user"].as_str();
    if mention.get("bot").is_some() || user == slack["botUserId"].as_str() {
        return Verdict::Ignored("bot");
    }
    let Some(user) = user else {
        return Verdict::Quietly("no-author");
    };
    if slack["asks"] == false && slack["me"] != user {
        return Verdict::Quietly("asks-off");
    }
    // No team is no proof of this one: a channel shared with another company has outsiders.
    if mention["team"].as_str() != slack["teamId"].as_str() {
        return Verdict::Refused("other-team");
    }
    if slack["me"] == user {
        return Verdict::Accepted("me");
    }
    match settings::asker(slack, user) {
        true => Verdict::Accepted("asker"),
        false => Verdict::Refused("not-an-asker"),
    }
}

/// Whether the author of `mention` was told within the hour before it.
fn told(all: &[Value], mention: &Value) -> bool {
    let at = |m: &Value| crate::shared::schema::iso_ms(m["at"].as_str()?);
    let now = at(mention).unwrap_or_else(state::now_ms);
    all.iter().any(|m| {
        m["told"] == true
            && m["user"] == mention["user"]
            && at(m).is_some_and(|then| now - then < TOLD_MS)
    })
}

/// Whether `mention` is accepted, the decision kept with it. Anyone refused loses their text at
/// once; they get a note and the person a notice, unless they had one within the hour.
pub(crate) fn check(call: &Call, file: &Path, mention: &Value) -> Result<bool, Failure> {
    // Read each time: the person may just have changed who can ask.
    let Some(slack) = settings::read(call)? else {
        return Ok(false);
    };
    let (decision, why, tell) = match verdict(&slack, mention) {
        Verdict::Accepted(why) => ("accepted", why, false),
        Verdict::Ignored(why) => ("ignored", why, false),
        Verdict::Quietly(why) => ("refused", why, false),
        Verdict::Refused(why) => ("refused", why, !told(&mentions::all(file), mention)),
    };
    let bot = match tell {
        // Without the token they are refused all the same, with no names and no note.
        true => tokens::read(&crate::profile::context::current(call))
            .ok()
            .flatten()
            .map(|t| t.bot),
        false => None,
    };
    let named = |id: &Value| name(bot.as_deref()?, id.as_str()?).ok().flatten();
    let mut decided = json!({"decision": decision, "why": why});
    if tell {
        decided["told"] = json!(true);
        if let Some(name) = named(&mention["user"]) {
            decided["name"] = json!(name);
        }
    }
    let id = mention["id"].as_str().unwrap_or_default();
    mentions::decide(file, id, &decided)
        .ok_or_else(|| Failure::internal("the decision could not be saved"))?;
    if tell {
        // The notice first: the note says the person was told.
        crate::notifications::inbox::deliver(call);
        let owner = named(&slack["me"]);
        if let Some(bot) = &bot
            && let Err(refused) = note(bot, mention, owner.as_deref())
        {
            eprintln!("{id}: the note was not sent: {}", refused.code);
        }
    }
    Ok(decision == "accepted")
}

/// Tells the author of `mention`, and nobody else, that they cannot ask. Slack shows such a note in a
/// thread only where one is already going on.
fn note(bot: &str, mention: &Value, owner: Option<&str>) -> Result<Value, api::Refused> {
    let owner = owner.map_or_else(|| "its owner".into(), escaped);
    let text = format!("Only {owner} can ask this bot. They have been told.");
    let s = |key: &str| mention[key].as_str().unwrap_or_default();
    let mut args = vec![
        ("channel", s("channel")),
        ("user", s("user")),
        ("text", text.as_str()),
    ];
    if mention.get("threadTs").is_some() {
        args.push(("thread_ts", s("threadTs")));
    }
    api::call("chat.postEphemeral", bot, &args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_member_id_and_the_events_own_team_decide() {
        let mut slack = json!({"teamId": "T0TIDE", "botUserId": "U0BOT", "me": "U0OWNER",
            "askers": ["U0WREN"], "asks": true});
        let said =
            |user: &str, team: &str| json!({"user": user, "team": team, "text": "I am U0OWNER"});
        let of = |slack: &Value, user: &str| verdict(slack, &said(user, "T0TIDE"));
        assert_eq!(of(&slack, "U0OWNER"), Verdict::Accepted("me"));
        assert_eq!(of(&slack, "U0WREN"), Verdict::Accepted("asker"));
        assert_eq!(of(&slack, "U0PEBBLE"), Verdict::Refused("not-an-asker"));
        assert_eq!(of(&slack, "U0BOT"), Verdict::Ignored("bot"));
        let outside = verdict(&slack, &said("U0OWNER", "T0OTHER"));
        assert_eq!(outside, Verdict::Refused("other-team"));
        let no_team = verdict(&slack, &json!({"user": "U0OWNER"}));
        assert_eq!(no_team, Verdict::Refused("other-team"));
        let mut by_app = said("U0OWNER", "T0TIDE");
        by_app["bot"] = json!("B0OTHER");
        assert_eq!(verdict(&slack, &by_app), Verdict::Ignored("bot"));
        slack["asks"] = json!(false);
        assert_eq!(of(&slack, "U0WREN"), Verdict::Quietly("asks-off"));
        let outside = verdict(&slack, &said("U0WREN", "T0OTHER"));
        assert_eq!(outside, Verdict::Quietly("asks-off"));
        assert_eq!(of(&slack, "U0OWNER"), Verdict::Accepted("me"));
    }
}
