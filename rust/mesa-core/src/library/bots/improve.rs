//! What the company improved in an installed bot, part by part, from three texts: the library's that this bot
//! has answered, the bot's own, and the library's new one. What makes the bot run, reach or cost more
//! waits for the person, and so does what this Mesa does not know; what they changed stays theirs.

use serde_json::{Value, json};

use crate::automations::rules;
use crate::bots::{home, note, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::bots::link::{self, Link, News};
use crate::library::bots::parts::{self, Parts};
use crate::library::bots::shelf::{self, Shelved};
use crate::library::bots::{apply, goals, words};
use crate::library::place::{Place, State};
use crate::shared::hash::sha256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The person had not changed it, and it lets the bot do no more: put in by itself.
    Itself,
    /// The person changed it: theirs stays, and the library's is offered.
    Kept,
    /// It makes the bot run, reach or cost more, or Mesa does not know what it does.
    Waits,
}

#[derive(Debug)]
pub struct Change {
    pub part: String,
    pub kind: Kind,
    pub yours: Option<Value>,
    pub theirs: Option<Value>,
    /// Whether it is a whole rule, what it asks with it.
    pub rule: bool,
    prompt: Option<Value>,
}

impl Change {
    /// The name of exactly this change, so a yes to it is to nothing else.
    fn id(&self, bot: &Value) -> String {
        let all = json!([bot["id"], self.part, self.yours, self.theirs, self.prompt]);
        sha256(all.to_string().as_bytes())[..16].to_owned()
    }

    /// The parts of the file it is about.
    pub fn parts(&self) -> Vec<String> {
        let name = self.part.strip_prefix("rule:").filter(|_| self.rule);
        let prompt = name.map(|name| format!("prompt:{name}"));
        [self.part.clone()].into_iter().chain(prompt).collect()
    }

    pub fn title(&self) -> String {
        match (self.part.strip_prefix("rule:"), &self.yours, &self.theirs) {
            (Some(name), None, Some(_)) => format!("A new rule: {name}"),
            (Some(name), _, None) => format!("The rule {name}, taken out"),
            _ => words::title(&self.part),
        }
    }

    pub fn row(&self, bot: &Value) -> Value {
        json!({
            "id": self.id(bot), "part": self.part, "title": self.title(),
            "yours": words::value(&self.part, self.yours.as_ref()),
            "theirs": words::value(&self.part, self.theirs.as_ref()),
            "asks": words::value("prompt", self.prompt.as_ref()),
            // Nothing puts in what this Mesa does not know.
            "known": !self.part.starts_with("other:"),
        })
    }
}

/// A bot on this Mac as it is now.
pub struct Here {
    pub bot: Value,
    pub rules: Vec<Value>,
    pub mine: Parts,
}

impl Here {
    pub fn of(call: &Call, config: &Value, link: &Link, bot: &Value) -> Result<Here, Failure> {
        let name = bot["name"].as_str().unwrap_or_default();
        let rules = rules::of_bot(call, name)?;
        let body = note::body(config, name)?;
        let file = parts::file_of(bot, note::text::purpose(&body), &rules, &link.rules);
        Ok(Here {
            bot: bot.clone(),
            mine: parts::of(&file),
            rules,
        })
    }

    /// The rule here that `part`, a rule or a check-in of the library's file, is.
    pub fn rule(&self, link: &Link, part: &str) -> Option<&Value> {
        let (kind, name) = part.split_once(':')?;
        let here = match link.rules.get(name) {
            Some(here) => here.as_str(),
            // Another rule of the library's has this name here, so this one is not here yet.
            None if link.rules.values().any(|here| here == name) => return None,
            None => name,
        };
        self.rules.iter().find(|rule| match kind {
            "check-in" => rule["preset"] == name,
            _ => rule["name"] == here && rule.get("preset").is_none(),
        })
    }
}

/// What the library's `new` parts change in the bot `here`, each with what becomes of it, and the parts it
/// has already.
pub fn changes(link: &Link, here: &Here, new: &Parts) -> (Vec<Change>, Vec<String>) {
    let (mut found, mut same) = (Vec::new(), Vec::new());
    let more = new.keys().filter(|key| !link.base.contains_key(*key));
    for part in link.base.keys().chain(more) {
        let (was, theirs) = (link.base.get(part), new.get(part));
        if was == theirs {
            continue;
        }
        let (placed, mine) = (&link.placed, &here.mine);
        let prompt = part
            .strip_prefix("rule:")
            .map(|name| format!("prompt:{name}"));
        let whole = |part: &str| {
            let sides = [&link.base, mine, new];
            sides.iter().any(|side| !side.contains_key(part))
        };
        if let Some(name) = part.strip_prefix("prompt:")
            && whole(&format!("rule:{name}"))
        {
            // Its rule's change brings it.
            continue;
        }
        let rule = prompt.is_some() && whole(part);
        let prompt = prompt.filter(|_| rule);
        let yours = mine.get(part);
        let has = |part: &str| {
            let (mine, new) = (mine.get(part), new.get(part));
            // The library caught up with the person's words; how far the bot got is its own.
            let words = |goals: Option<&Value>| parts::stateless(goals.unwrap_or(&Value::Null));
            let caught = part == "goals" && words(mine) == words(new) && words(was) != words(new);
            mine == new || caught
        };
        // The bot's memory is not compared, so its lessons are always put in.
        if part != "lessons" && has(part) && prompt.as_deref().is_none_or(has) {
            same.extend([part.clone()].into_iter().chain(prompt));
            continue;
        }
        let own = |part: &str| {
            let sides = [placed, mine].map(|side| side.get(part).cloned());
            if part == "goals" {
                let [a, b] = sides.map(|s| parts::stateless(&s.unwrap_or_default()));
                return a != b;
            }
            sides[0] != sides[1]
        };
        let changed = own(part) || prompt.as_deref().is_some_and(own);
        let kind = match part.split_once(':').map_or(&**part, |(kind, _)| kind) {
            "other" => Kind::Waits,
            "lessons" => Kind::Itself,
            _ if changed => Kind::Kept,
            // One that is on was the person's choice.
            "rule" | "check-in" if theirs.is_none() => {
                match here.rule(link, part).is_some_and(|r| r["enabled"] == true) {
                    true => Kind::Kept,
                    false => Kind::Itself,
                }
            }
            "skill" if theirs.is_none() => Kind::Itself,
            "purpose" | "prompt" => Kind::Itself,
            "goals" => goals::kind(&here.bot, was, theirs),
            _ => Kind::Waits,
        };
        found.push(Change {
            part: part.clone(),
            kind,
            yours: yours.cloned(),
            theirs: theirs.cloned(),
            rule,
            prompt: prompt.and_then(|p| new.get(&p).cloned()),
        });
    }
    (found, same)
}

/// `parts` answered: the library's text of each is no news any more.
pub fn answered(link: &mut Link, parts: &[String], new: &Parts) {
    copied(&mut link.base, parts, new);
}

/// `parts` as they are here now, from which a person's own change differs.
pub fn placed(link: &mut Link, parts: &[String], now: &Parts) {
    copied(&mut link.placed, parts, now);
}

fn copied(to: &mut Parts, parts: &[String], from: &Parts) {
    for part in parts {
        match from.get(part) {
            Some(value) => drop(to.insert(part.clone(), value.clone())),
            None => drop(to.shift_remove(part)),
        }
    }
}

/// Every bot of this library looked at after a look at the library itself. One that cannot be improved
/// now, as something holds it, is tried again at the next look.
pub fn look(call: &Call, state: &State) -> Result<(), Failure> {
    let links = link::all(call, &state.start)?;
    if links.is_empty() || crate::profile::managed::rules::on("bots.enabled").is_err() {
        return Ok(());
    }
    let repo = crate::library::versions::take::copy(&Place::here(call))?;
    let shelf = shelf::read(&repo, state)?;
    let bots = store::list(call)?;
    for old in links {
        let Some(bot) = bots.iter().find(|bot| bot["id"] == old.bot.as_str()) else {
            link::drop(call, &old)?;
            continue;
        };
        let shelved = shelf.iter().find(|s| s.name == old.item);
        let looked = !old.gone && shelved.is_some_and(|s| s.blob == old.seen);
        if old.gone || looked && old.problem.is_none() {
            continue;
        }
        let name = bot["name"].as_str().unwrap_or_default();
        let done = home::alone(call, name, |bot| {
            // Read again: the person may have answered since.
            let Some(link) = link::find(call, &state.start, &old.bot)? else {
                return Ok(());
            };
            one(call, state, (bot, link), shelved)
        });
        if let Err(failed) = done
            && let Some(mut link) = link::find(call, &state.start, &old.bot)?
        {
            link.problem = Some(failed.message);
            link::save(call, &link)?;
        }
    }
    Ok(())
}

fn one(
    call: &Call,
    state: &State,
    (bot, mut link): (&Value, Link),
    shelved: Option<&Shelved>,
) -> Result<(), Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let Some(shelved) = shelved else {
        // Its own person's, not merged yet.
        if link.proposed {
            return Ok(());
        }
        link.gone = true;
        link::save(call, &link)?;
        crate::library::versions::news::bot_gone(call, state, (name, &link.item));
        return Ok(());
    };
    let new = match &shelved.file {
        Ok(file) => parts::of(file),
        Err(why) => return Err(Failure::usage(why.clone())),
    };
    link.problem = None;
    let config = crate::profile::config::opened(call)?;
    let here = Here::of(call, &config, &link, bot)?;
    if link.proposed {
        // Another bot of this name is not this one.
        if new != link.base {
            return link::drop(call, &link);
        }
        (link.proposed, link.seen) = (false, shelved.blob.clone());
        return link::save(call, &link);
    }
    let (all, same) = changes(&link, &here, &new);
    answered(&mut link, &same, &new);
    placed(&mut link, &same, &new);
    for change in all.iter().filter(|c| c.kind == Kind::Itself) {
        apply::put(call, &config, &mut link, &change.part, &new)?;
        // Kept one by one, with its news: after a later one failed, what is in is neither put in again
        // nor left unsaid.
        answered(&mut link, &change.parts(), &new);
        let now = Here::of(call, &config, &link, &store::get(call, name)?)?;
        placed(&mut link, &change.parts(), &now.mine);
        let mut changed = link.news.take().map(|n| n.changed).unwrap_or_default();
        changed.retain(|title| *title != change.title());
        changed.push(change.title());
        link.news = Some(News {
            version: state.version.clone(),
            at: crate::shared::state::now_iso(),
            changed,
        });
        link::save(call, &link)?;
        let part = std::slice::from_ref(&change.part);
        crate::library::audit::bot(call, "library.bot_improved", &link.item, part, "itself");
    }
    // Only now: a look that ended half way is made again.
    link.seen = shelved.blob.clone();
    link::save(call, &link)?;
    let told = link
        .news
        .as_ref()
        .filter(|n| n.version.commit == state.version.commit);
    let told = told.map_or(&[][..], |n| &n.changed);
    if !all.is_empty() {
        crate::library::versions::news::bot_improved(
            call,
            state,
            (name, &shelved.blob),
            told,
            &all,
        );
    }
    Ok(())
}
