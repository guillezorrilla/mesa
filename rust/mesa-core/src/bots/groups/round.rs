//! Whose turn it is in a group: what a post of the person, an answer and a turn that failed lead to.
//! Pure over the group's state (log.rs), so nothing here starts a session.

use serde_json::{Value, json};

/// The most turns one post of the person leads to by a bot's words, its asks and what comes back.
pub(crate) const BOT_TURNS: usize = 10;
/// The most bots that wait for each other in one chain of asks, the first included.
pub(crate) const DEPTH: usize = 3;
/// A post's `to` when it is for all of them, whose answers the lead sums up.
pub(crate) const EVERYONE: [&str; 1] = ["everyone"];

/// A group as its rounds need it: its members' ids and names, and its lead's id.
pub(crate) struct Team {
    pub members: Vec<(String, String)>,
    pub lead: String,
}

impl Team {
    pub fn name(&self, id: &str) -> &str {
        let of = self.members.iter().find(|(member, _)| member == id);
        of.map_or("a bot that was removed", |(_, name)| name)
    }

    /// The member called `name`, in any case.
    pub fn id(&self, name: &str) -> Option<&str> {
        let of = |(_, member): &&(String, String)| member.eq_ignore_ascii_case(name);
        self.members.iter().find(of).map(|(id, _)| id.as_str())
    }

    /// The members the lines of `text` that start with `@name` ask, each once.
    fn asked(&self, text: &str) -> Vec<&str> {
        let mut asked = Vec::new();
        let mut fenced = false;
        for line in text.lines().map(str::trim_start) {
            fenced ^= line.starts_with("```");
            let Some(rest) = line.strip_prefix('@').filter(|_| !fenced) else {
                continue;
            };
            let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '-');
            let id = self.id(rest[..end.unwrap_or(rest.len())].trim_end_matches('-'));
            asked.extend(id.filter(|id| !asked.contains(id)));
        }
        asked
    }
}

pub(crate) fn empty() -> Value {
    json!({"messages": [], "turns": [], "posts": 0, "chats": {}})
}

fn list<'a>(state: &'a Value, key: &str) -> &'a [Value] {
    state[key].as_array().map(Vec::as_slice).unwrap_or_default()
}

fn push(state: &mut Value, key: &str, entry: Value) {
    if let Some(all) = state[key].as_array_mut() {
        all.push(entry);
    }
}

/// `text` of `from` (the person, mesa or a bot's id) said in the group.
pub(crate) fn say(state: &mut Value, post: &Value, from: &str, text: &str, more: Value) {
    let mut message = json!({"n": list(state, "messages").len() + 1, "post": post,
        "at": crate::shared::state::now_iso(), "from": from, "text": text});
    if let (Some(message), Some(more)) = (message.as_object_mut(), more.as_object()) {
        message.extend(more.clone());
    }
    push(state, "messages", message);
}

/// Whether a turn waits or runs.
pub(crate) fn is_open(turn: &Value) -> bool {
    matches!(
        turn["state"].as_str(),
        Some("waiting" | "starting" | "running")
    )
}

fn add(state: &mut Value, post: &Value, bot: &str, why: &str, chain: &[&str]) {
    let id = format!("t{}", list(state, "turns").len() + 1);
    let turn = json!({"id": id, "post": post, "bot": bot, "why": why, "chain": chain,
        "state": "waiting"});
    push(state, "turns", turn);
}

/// The person's `text` to everyone, to some members, or with none to the lead: its turns wait.
pub(crate) fn post(state: &mut Value, team: &Team, to: &[&str], text: &str) {
    let n = json!(state["posts"].as_u64().unwrap_or_default() + 1);
    state["posts"] = n.clone();
    let lead = [team.lead.as_str()];
    let to = if to.is_empty() { &lead } else { to };
    say(state, &n, "person", text, json!({"to": to}));
    let others = team.members.iter().map(|(id, _)| id.as_str());
    let others: Vec<&str> = others.filter(|id| *id != team.lead).collect();
    let asked = if to == EVERYONE { &others } else { to };
    for id in asked {
        add(state, &n, id, "post", &[id]);
    }
}

pub(crate) fn turn_mut<'a>(state: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    let turns = state["turns"].as_array_mut()?;
    turns.iter_mut().find(|turn| turn["id"] == id)
}

/// The next turn that may start now: of a bot that has no other under way here.
pub(crate) fn next(state: &Value) -> Option<Value> {
    let turns = list(state, "turns");
    let busy = |bot: &Value| {
        let on = |t: &Value| t["bot"] == *bot && is_open(t) && t["state"] != "waiting";
        turns.iter().any(on)
    };
    let mut waiting = turns.iter().filter(|t| t["state"] == "waiting");
    waiting.find(|t| !busy(&t["bot"])).cloned()
}

/// The turn `id` answered with `text` after `took` ms: said in the group, and what it asks waits.
pub(crate) fn answered(state: &mut Value, team: &Team, id: &str, text: &str, took: i64) {
    let Some(turn) = turn_mut(state, id).filter(|turn| is_open(turn)) else {
        return;
    };
    turn["state"] = json!("done");
    let turn = turn.clone();
    let bot = turn["bot"].as_str().unwrap_or_default();
    say(
        state,
        &turn["post"],
        bot,
        text,
        json!({"took": took, "turn": id}),
    );
    ask(state, team, &turn, text);
    settle(state, team, &turn["post"]);
}

/// What `bot` said with no turn of the group under way, as when its worker reported.
pub(crate) fn volunteered(state: &mut Value, team: &Team, bot: &str, text: &str) {
    let post = state["posts"].clone();
    say(state, &post, bot, text, json!({}));
    if state["stopped"] == post {
        return;
    }
    let turn = json!({"id": "", "post": post, "bot": bot, "why": "post", "chain": [bot]});
    ask(state, team, &turn, text);
    settle(state, team, &post);
}

/// The turn `id` ended with no answer, for `why`: the group reads it, and goes on without it.
pub(crate) fn failed(state: &mut Value, team: &Team, id: &str, why: &str) {
    let Some(turn) = turn_mut(state, id).filter(|turn| is_open(turn)) else {
        return;
    };
    turn["state"] = json!("failed");
    let turn = turn.clone();
    let name = team.name(turn["bot"].as_str().unwrap_or_default());
    let said = format!("{name} did not answer: {why}");
    say(state, &turn["post"], "mesa", &said, json!({"turn": id}));
    settle(state, team, &turn["post"]);
}

/// Every open turn ended and nothing more started for the posts there are: the turns that ran.
pub(crate) fn stop(state: &mut Value) -> Vec<Value> {
    state["stopped"] = state["posts"].clone();
    let mut ran = Vec::new();
    for turn in state["turns"].as_array_mut().into_iter().flatten() {
        if is_open(turn) {
            if turn["state"] != "waiting" {
                ran.push(turn.clone());
            }
            turn["state"] = json!("stopped");
        }
    }
    ran
}

/// The open turns of `bot` ended, which the group reads and goes on without: the turns that ran.
pub(crate) fn stop_one(state: &mut Value, team: &Team, bot: &str) -> Vec<Value> {
    let open = list(state, "turns").iter();
    let open: Vec<Value> = (open.filter(|turn| turn["bot"] == bot && is_open(turn)))
        .cloned()
        .collect();
    for id in open.iter().filter_map(|turn| turn["id"].as_str()) {
        failed(state, team, id, "you stopped it");
        // Not failed: what it still says is no answer.
        if let Some(turn) = turn_mut(state, id) {
            turn["state"] = json!("stopped");
        }
    }
    open.into_iter()
        .filter(|turn| turn["state"] != "waiting")
        .collect()
}

/// Turns for the members that `text`, the answer of `turn`, asks: each comes back to the one that asked.
fn ask(state: &mut Value, team: &Team, turn: &Value, text: &str) {
    // The last word at a limit asks nobody.
    if turn["why"] == "close" {
        return;
    }
    let bot = turn["bot"].as_str().unwrap_or_default();
    let chain = chain_of(turn);
    let chain: Vec<&str> = chain.iter().map(String::as_str).collect();
    let mut left_out = Vec::new();
    let mut limited = false;
    for other in team.asked(text).into_iter().filter(|other| *other != bot) {
        if chain.contains(&other) {
            left_out.push(format!(
                "{} already waits for this answer",
                team.name(other)
            ));
        } else if chain.len() >= DEPTH {
            left_out.push(format!("{} would be one ask too deep", team.name(other)));
            limited = true;
        } else if caused(state, &turn["post"]) >= BOT_TURNS {
            left_out.push(format!(
                "{} would be over the limit of {BOT_TURNS} turns between bots for one post",
                team.name(other)
            ));
            limited = true;
        } else {
            let mut chain = chain.clone();
            chain.push(other);
            add(state, &turn["post"], other, "asked", &chain);
        }
    }
    if !left_out.is_empty() {
        let said = format!("Not asked: {}.", left_out.join("; "));
        say(state, &turn["post"], "mesa", &said, json!({}));
    }
    if limited {
        state["limited"] = turn["post"].clone();
    }
}

/// The bots that wait for each other down to the one of `turn`, the last.
fn chain_of(turn: &Value) -> Vec<String> {
    let chain = turn["chain"].as_array().into_iter().flatten();
    chain
        .filter_map(|id| id.as_str().map(str::to_owned))
        .collect()
}

/// How many turns of `post` a bot's words led to.
fn caused(state: &Value, post: &Value) -> usize {
    let of = |t: &&Value| t["post"] == *post && matches!(t["why"].as_str(), Some("asked" | "back"));
    list(state, "turns").iter().filter(of).count()
}

/// What follows once a turn of `post` is over: an asker whose asks are all answered goes on, and when
/// nothing is open the lead has the last word of what went to everyone or hit a limit.
fn settle(state: &mut Value, team: &Team, post: &Value) {
    let mut askers: Vec<Vec<String>> = Vec::new();
    for asked in list(state, "turns") {
        if asked["post"] == *post && asked["why"] == "asked" && asked["told"] != true {
            let mut asker = chain_of(asked);
            asker.pop();
            if !askers.contains(&asker) {
                askers.push(asker);
            }
        }
    }
    // The deepest first: what it adds keeps the one above it waiting.
    askers.sort_by_key(|asker| std::cmp::Reverse(asker.len()));
    for asker in askers {
        let under = |t: &Value| {
            let chain = chain_of(t);
            t["post"] == *post && chain.len() > asker.len() && chain.starts_with(&asker)
        };
        let waits =
            |t: &Value| is_open(t) && (under(t) || t["post"] == *post && chain_of(t) == asker);
        if list(state, "turns").iter().any(waits) {
            continue;
        }
        for turn in state["turns"].as_array_mut().into_iter().flatten() {
            if under(turn) {
                turn["told"] = json!(true);
            }
        }
        let Some(bot) = asker.last() else { continue };
        // Past the limit the lead's last word stands for it.
        if caused(state, post) < BOT_TURNS {
            let chain: Vec<&str> = asker.iter().map(String::as_str).collect();
            add(state, post, bot, "back", &chain);
        } else {
            state["limited"] = post.clone();
        }
    }
    close(state, team, post);
}

fn close(state: &mut Value, team: &Team, post: &Value) {
    let turns = list(state, "turns");
    let of = |t: &&Value| t["post"] == *post;
    let over = !turns.iter().filter(of).any(is_open);
    let closed = turns.iter().filter(of).any(|t| t["why"] == "close");
    let everyone = list(state, "messages")
        .iter()
        .filter(of)
        .any(|m| m["to"] == json!(EVERYONE));
    let led = turns.iter().filter(of).any(|t| t["why"] == "final");
    if !over || closed || state["stopped"] == *post {
        return;
    }
    let lead = team.lead.clone();
    if state["limited"] == *post {
        add(state, post, &lead, "close", &[lead.as_str()]);
    } else if everyone && !led {
        add(state, post, &lead, "final", &[lead.as_str()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn team() -> Team {
        let member = |id: &str, name: &str| (id.to_owned(), name.to_owned());
        Team {
            members: vec![
                member("a", "maya"),
                member("b", "reef"),
                member("c", "scout"),
                member("d", "tern"),
            ],
            lead: "a".into(),
        }
    }

    /// The turns open now, as bot and why.
    fn open(state: &Value) -> Vec<(String, String)> {
        let text = |v: &Value| v.as_str().unwrap().to_owned();
        let open = list(state, "turns").iter().filter(|t| is_open(t));
        open.map(|t| (text(&t["bot"]), text(&t["why"]))).collect()
    }

    fn is(state: &Value, expected: &[(&str, &str)]) {
        let now = open(state);
        let now: Vec<(&str, &str)> = now.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        assert_eq!(now, expected, "{state}");
    }

    fn answer(state: &mut Value, text: &str) {
        let id = next(state).unwrap()["id"].as_str().unwrap().to_owned();
        answered(state, &team(), &id, text, 1000);
    }

    #[test]
    fn a_post_goes_to_the_lead_to_one_or_to_all_with_the_lead_last() {
        let mut state = empty();
        post(&mut state, &team(), &[], "Ready?");
        is(&state, &[("a", "post")]);
        answer(&mut state, "Yes");
        is(&state, &[]);
        post(&mut state, &team(), &["b"], "And you?");
        answer(&mut state, "Yes");
        is(&state, &[]);
        post(&mut state, &team(), &EVERYONE, "All?");
        is(&state, &[("b", "post"), ("c", "post"), ("d", "post")]);
        answer(&mut state, "Yes");
        let id = next(&state).unwrap()["id"].as_str().unwrap().to_owned();
        failed(&mut state, &team(), &id, "it is paused");
        answer(&mut state, "Yes");
        is(&state, &[("a", "final")]);
        answer(&mut state, "All are, scout aside");
        is(&state, &[]);
        // Each of those named answers the person, and nobody sums up.
        post(&mut state, &team(), &["c", "b"], "You two?");
        is(&state, &[("c", "post"), ("b", "post")]);
        answer(&mut state, "Yes");
        answer(&mut state, "Yes");
        is(&state, &[]);
    }

    #[test]
    fn an_ask_comes_back_to_the_bot_that_asked_once_all_answered() {
        let mut state = empty();
        post(&mut state, &team(), &[], "Ready?");
        answer(
            &mut state,
            "I ask them, as @tern would.\n@reef is it built?\n@scout is it tested?\n```\n@tern no\n```",
        );
        is(&state, &[("b", "asked"), ("c", "asked")]);
        answer(&mut state, "Built\n@maya I am done\n@tern and yours?");
        is(&state, &[("c", "asked"), ("d", "asked")]);
        answer(&mut state, "Tested");
        is(&state, &[("d", "asked")]);
        answer(&mut state, "Mine too");
        is(&state, &[("b", "back")]);
        answer(&mut state, "Both built");
        is(&state, &[("a", "back")]);
        answer(&mut state, "Ready");
        is(&state, &[]);
    }

    #[test]
    fn bots_that_keep_asking_end_with_the_leads_last_word() {
        let mut state = empty();
        post(&mut state, &team(), &[], "Go");
        for turn in 0..50 {
            let Some(next) = next(&state) else { break };
            assert!(turn < 20, "{state}");
            let id = next["id"].as_str().unwrap().to_owned();
            answered(
                &mut state,
                &team(),
                &id,
                "@maya x\n@reef x\n@scout x\n@tern x",
                1,
            );
        }
        is(&state, &[]);
        assert!(caused(&state, &json!(1)) <= BOT_TURNS);
        let last = list(&state, "turns").last().unwrap();
        assert_eq!((&last["bot"], &last["why"]), (&json!("a"), &json!("close")));
    }

    #[test]
    fn a_stop_ends_every_turn_and_a_late_word_starts_none() {
        let mut state = empty();
        post(&mut state, &team(), &EVERYONE, "Go");
        let first = next(&state).unwrap()["id"].as_str().unwrap().to_owned();
        turn_mut(&mut state, &first).unwrap()["state"] = json!("running");
        assert_eq!(stop(&mut state).len(), 1);
        answered(&mut state, &team(), &first, "@maya late", 1);
        volunteered(&mut state, &team(), "b", "@maya my worker is done");
        is(&state, &[]);
        post(&mut state, &team(), &[], "Again");
        is(&state, &[("a", "post")]);
    }

    #[test]
    fn with_one_bot_stopped_the_others_go_on_and_the_lead_still_sums_up() {
        let mut state = empty();
        post(&mut state, &team(), &EVERYONE, "Go");
        let first = next(&state).unwrap()["id"].as_str().unwrap().to_owned();
        turn_mut(&mut state, &first).unwrap()["state"] = json!("running");
        assert_eq!(stop_one(&mut state, &team(), "b").len(), 1);
        is(&state, &[("c", "post"), ("d", "post")]);
        answer(&mut state, "Yes");
        answer(&mut state, "Yes");
        is(&state, &[("a", "final")]);
    }
}
