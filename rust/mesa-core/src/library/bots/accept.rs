//! `mesa library improvements`, `accept` and `leave-out`: what the company improved in the bots of this Mac, and
//! the person's answer to what waits for them.

use serde_json::{Value, json};

use crate::bots::{home, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::bots::improve::{Change, Here, Kind, answered, changes, placed};
use crate::library::bots::link::{self, Link};
use crate::library::bots::parts::{self, Parts};
use crate::library::bots::shelf::Shelved;
use crate::library::bots::{apply, command::Library};
use crate::library::staff::Said;

/// What the library's text would still change in `here`, but for what is put in by itself.
fn open(library: &Library, link: &Link, here: &Here) -> (Parts, Vec<Change>) {
    let shelved = library.shelf.iter().find(|s| s.name == link.item);
    let file = shelved.and_then(|s: &Shelved| s.file.as_ref().ok());
    let Some(new) = file.filter(|_| !link.proposed && !link.gone).map(parts::of) else {
        return (Parts::new(), Vec::new());
    };
    let (mut all, _) = changes(link, here, &new);
    all.retain(|c| c.kind != Kind::Itself);
    (new, all)
}

/// The improvements of the bot of `link`; none when there is nothing to say.
fn row(call: &Call, library: &Library, link: &Link, bot: &Value) -> Result<Option<Value>, Failure> {
    let here = Here::of(call, &library.config, link, bot)?;
    let (_, all) = open(library, link, &here);
    if link.news.is_none() && all.is_empty() && !link.gone && link.problem.is_none() {
        return Ok(None);
    }
    let of = |kind: Kind| -> Vec<Value> {
        let some = all.iter().filter(|c| c.kind == kind);
        some.map(|c| c.row(bot)).collect()
    };
    let mut version = link.news.as_ref().map(|news| news.version.clone());
    // The host may have named its approver since.
    if let Some(version) = version
        .as_mut()
        .filter(|v| v.commit == library.state.version.commit)
    {
        *version = library.state.version.clone();
    }
    Ok(Some(json!({
        "bot": bot["name"], "item": link.item, "company": library.state.name, "gone": link.gone,
        "problem": link.problem, "version": version, "at": link.news.as_ref().map(|n| &n.at),
        "changed": link.news.as_ref().map_or(&[][..], |n| &n.changed),
        "kept": of(Kind::Kept), "waits": of(Kind::Waits),
    })))
}

pub fn improvements(call: &Call) -> Said {
    let library = Library::open(call)?;
    let bots = store::list(call)?;
    let wanted = call.arg("bot");
    if !wanted.is_empty() {
        store::get(call, wanted)?;
    }
    let mut rows = Vec::new();
    for link in &library.links {
        let bot = store::by_id(&bots, &json!(link.bot));
        let bot = bot.filter(|b| wanted.is_empty() || b["name"] == wanted);
        if let Some(bot) = bot {
            rows.extend(row(call, &library, link, bot)?);
        }
    }
    let lines: Vec<String> = rows.iter().map(said).collect();
    let text = match lines.is_empty() {
        true => "nothing new for your bots".to_owned(),
        false => lines.join("\n\n"),
    };
    Ok((json!(rows), text))
}

/// A row as a terminal shows it.
fn said(row: &Value) -> String {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let (bot, company) = (text(&row["bot"]), text(&row["company"]));
    if row["gone"] == true {
        return format!(
            "{company} took {bot} out of its library. It stays here as it is, and is yours.\n  Seen: mesa library leave-out {bot}"
        );
    }
    let mut lines = vec![format!("{company} improved {bot}")];
    let changed = row["changed"].as_array().into_iter().flatten();
    lines.extend(changed.map(|c| format!("  Changed by itself: {}", text(c))));
    for (key, label) in [("kept", "Yours, kept"), ("waits", "Needs your yes")] {
        for change in row[key].as_array().into_iter().flatten() {
            lines.push(format!(
                "  {label}: {} ({})",
                text(&change["title"]),
                text(&change["id"])
            ));
            for (side, name) in [("yours", "yours"), ("theirs", &*company), ("asks", "asks")] {
                let lines_of = change[side].as_str().into_iter().flat_map(str::lines);
                lines.extend(lines_of.map(|line| format!("    {name}: {line}")));
            }
        }
    }
    lines.extend(
        row["problem"]
            .as_str()
            .map(|p| format!("  ! not put in yet: {p}")),
    );
    lines.push(format!(
        "  mesa library accept {bot} <id>, or mesa library leave-out {bot} [id]. It runs on your plan."
    ));
    lines.join("\n")
}

/// The one the person means, exactly as they read it.
fn named<'a>(all: &'a [Change], bot: &Value, id: &str) -> Result<&'a Change, Failure> {
    all.iter().find(|c| c.row(bot)["id"] == id).ok_or_else(|| {
        let name = bot["name"].as_str().unwrap_or_default();
        Failure::usage(format!(
            "that is not what waits for {name} now: look again with mesa library improvements {name}"
        ))
    })
}

/// The bot `call` names and its link, while nothing else changes it.
fn alone(call: &Call, f: impl FnOnce(&Library, &Value, Link) -> Said) -> Said {
    home::alone(call, call.arg("bot"), |bot| {
        let library = Library::open(call)?;
        let id = bot["id"].as_str().unwrap_or_default();
        let link = library.links.iter().find(|link| link.bot == id).cloned();
        let link = link.ok_or_else(|| {
            let message = format!(
                "{} did not come from {}'s library",
                call.arg("bot"),
                library.state.name
            );
            Failure::new("not_found", message)
        })?;
        f(&library, bot, link)
    })
}

/// `link` after an answer: with nothing left that waits, what it only told of is seen too.
fn settled(link: &mut Link, left: &[&Change], new: &Parts) {
    if left.iter().any(|c| c.kind == Kind::Waits) {
        return;
    }
    left.iter().for_each(|c| answered(link, &c.parts(), new));
    link.news = None;
}

pub fn accept(call: &Call) -> Said {
    alone(call, |library, bot, mut link| {
        let here = Here::of(call, &library.config, &link, bot)?;
        let (new, all) = open(library, &link, &here);
        let change = named(&all, bot, call.arg("change"))?;
        apply::put(call, &library.config, &mut link, &change.part, &new)?;
        answered(&mut link, &change.parts(), &new);
        let bot = store::get(call, call.arg("bot"))?;
        let now = Here::of(call, &library.config, &link, &bot)?;
        placed(&mut link, &change.parts(), &now.mine);
        let left: Vec<&Change> = all.iter().filter(|c| c.part != change.part).collect();
        settled(&mut link, &left, &new);
        link::save(call, &link)?;
        let part = std::slice::from_ref(&change.part);
        crate::library::audit::bot(call, "library.bot_improved", &link.item, part, "person");
        let on = here_on(&now, &link, &change.part);
        let off = match on {
            Some(false) => " It is switched off: turn it on when you want it to run.",
            _ => "",
        };
        let text = format!("{}: {} is in.{off}", call.arg("bot"), change.title());
        Ok((
            json!({"bot": bot["name"], "part": change.part, "on": on}),
            text,
        ))
    })
}

/// Whether the rule or check-in `part` is on; none for what is neither.
fn here_on(here: &Here, link: &Link, part: &str) -> Option<bool> {
    let runs = part.starts_with("rule:") || part.starts_with("check-in:");
    let rule = here.rule(link, part).filter(|_| runs)?;
    Some(rule["enabled"] == true)
}

pub fn leave_out(call: &Call) -> Said {
    alone(call, |library, bot, mut link| {
        let name = &bot["name"];
        if link.gone {
            link::drop(call, &link)?;
            return Ok((json!({"bot": name, "left": []}), "seen; it is yours".into()));
        }
        let here = Here::of(call, &library.config, &link, bot)?;
        let (new, all) = open(library, &link, &here);
        let (out, left): (Vec<&Change>, Vec<&Change>) = match call.arg("change") {
            // What waits is answered one by one.
            "" => all.iter().partition(|c| c.kind == Kind::Kept),
            id => {
                let one = &named(&all, bot, id)?.part;
                all.iter().partition(|c| c.part == *one)
            }
        };
        out.iter()
            .for_each(|c| answered(&mut link, &c.parts(), &new));
        settled(&mut link, &left, &new);
        if call.arg("change").is_empty() {
            link.news = link.news.filter(|_| !left.is_empty());
        }
        link::save(call, &link)?;
        let titles: Vec<String> = out.iter().map(|c| c.title()).collect();
        let text = format!("{}: left out {}", call.arg("bot"), titles.join(", "));
        let text = if titles.is_empty() {
            "seen".to_owned()
        } else {
            text
        };
        Ok((json!({"bot": name, "left": titles}), text))
    })
}
