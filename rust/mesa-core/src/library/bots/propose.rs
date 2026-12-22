//! `mesa library propose-bot`: a person's own bot, or their change to one of the company's, sent for approval.
//! Nothing goes along unasked: they name each part and each lesson, and see the very file that would leave
//! this Mac. A bot's memory, chats, reports, permission mode, keys, Slack and project are in no part.

use serde_json::{Value, json};

use crate::bots::{bot_file, goals, store, transfer};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::bots::command::Library;
use crate::library::bots::improve::Here;
use crate::library::bots::link::{self, Link};
use crate::library::bots::parts::{self, Parts};
use crate::library::bots::{shelf, words};
use crate::library::compare;
use crate::library::content::File;
use crate::library::desk::Desk;
use crate::library::draft::of_item;
use crate::library::propose::{Outgoing, send};
use crate::library::repo::Repo;
use crate::library::staff::Said;
use crate::profile::context::person_only;

/// What would be sent, beside what the main branch has.
struct Draft {
    bot: Value,
    item: String,
    link: Option<Link>,
    /// The parts that differ, which the person picks from.
    parts: Vec<Value>,
    /// The parts as they are here once it is the library's: what is not in it, or otherwise, is the person's own.
    placed: Parts,
    file: Value,
    out: Outgoing,
}

fn drafted(call: &Call, library: &Library, repo: &Repo, main: &str) -> Result<Draft, Failure> {
    let bot = store::get(call, call.arg("bot"))?;
    let id = bot["id"].as_str().unwrap_or_default();
    let link = library
        .links
        .iter()
        .find(|l| l.bot == id && !l.gone)
        .cloned();
    let item = match &link {
        Some(link) => link.item.clone(),
        None => bot["name"].as_str().unwrap_or_default().to_owned(),
    };
    let tree = repo.sure_tree(main).map_err(Failure::internal)?;
    let own = link.as_ref().is_some_and(|link| !link.proposed);
    let theirs = shelf::of(repo, tree.clone()).map_err(Failure::internal)?;
    let theirs = theirs.into_iter().find(|s| s.name == item);
    if theirs.is_some() && !own {
        let message = format!(
            "{} has another bot {item} already: give yours another name first (mesa bots set {item} name <new>)",
            library.state.name
        );
        return Err(Failure::usage(message));
    }
    let theirs = theirs.map(|s| s.file.map_err(Failure::usage)).transpose()?;
    let blank = Link::default();
    let here = Here::of(call, &library.config, link.as_ref().unwrap_or(&blank), &bot)?;
    let strip = transfer::stripped(call, &library.config)?;
    let mut mine = Parts::new();
    for (part, value) in &here.mine {
        mine.insert(part.clone(), bot_file::texts(value, &strip));
    }
    let new = theirs.is_none();
    let mut file = theirs.unwrap_or_else(|| {
        json!({"kind": bot_file::KIND, "version": bot_file::VERSION, "name": item,
            "purpose": mine["purpose"], "goals": [], "rules": [], "checkIns": {},
            "agent": bot["agent"], "skills": [], "lessons": []})
    });
    let was = parts::of(&file);
    // How far this Mac's bot got is its own.
    mine.insert("goals".into(), unstarted(&mine["goals"], &was["goals"]));
    let mut differ = differing(&mine, &was, link.as_ref());
    // What only the company changed is an improvement to answer, not this person's change to send.
    let untouched = |part: &str| {
        let placed = link.as_ref().map(|l| l.placed.get(part));
        placed.is_some_and(|placed| placed == here.mine.get(part))
    };
    differ.retain(|d| d["newer"] != true || !untouched(d["part"].as_str().unwrap_or_default()));
    picked(call, &differ, &mine, &mut file)?;
    let given = bot_file::lessons(&strip(call.values.value("lessons").unwrap_or_default()))?;
    // The ones shared before stay, or this would take them out.
    let mut lessons = file["lessons"].as_array().cloned().unwrap_or_default();
    for lesson in given {
        if !lessons.contains(&json!(lesson)) {
            lessons.push(json!(lesson));
        }
    }
    file["lessons"] = json!(lessons);
    // A rule's name is a text too.
    let file = bot_file::texts(&file, &strip);
    let shared = parts::of(&file);
    let mut placed = shared.clone();
    for (part, value) in &here.mine {
        if shared.get(part) == mine.get(part) {
            placed.insert(part.clone(), value.clone());
        }
    }
    let path = shelf::path(&item);
    let main = of_item(&path, &tree);
    let text = format!("{}\n", crate::shared::js_json::pretty(&file));
    // One with nothing picked is the library's as it stands, however that is written.
    let mine_entries = if !new && shared == was {
        main.clone()
    } else {
        let bytes = text.into_bytes();
        let own = File {
            path: path.clone(),
            executable: false,
            bytes,
        };
        let kept = repo.entries(&[own]);
        kept.ok_or_else(|| Failure::internal("git could not keep your change"))?
    };
    let name = bot["name"].as_str().unwrap_or_default();
    let out = Outgoing {
        name: item.clone(),
        item: path,
        main,
        mine: mine_entries,
        sent: link.as_ref().and_then(|l| l.sent),
        behind: None,
        look: format!("mesa library propose-bot {name} --check"),
    };
    Ok(Draft {
        bot,
        item,
        link,
        parts: differ,
        placed,
        file,
        out,
    })
}

/// `goals` each where the library has it, or at its start.
fn unstarted(goals: &Value, theirs: &Value) -> Value {
    let find = |items: &Value, item: &Value| {
        let mut items = items.as_array().into_iter().flatten();
        items
            .find(|i| i["text"] == item["text"])
            .cloned()
            .unwrap_or_default()
    };
    let mut goals = goals.clone();
    for goal in goals.as_array_mut().into_iter().flatten() {
        let old = find(theirs, goal);
        goal["state"] = json!(goals::state(&old));
        for m in goal["milestones"].as_array_mut().into_iter().flatten() {
            m["state"] = json!(goals::state(&find(&old["milestones"], m)));
        }
    }
    goals
}

/// The parts of `mine` that the library's text, `was`, has otherwise, each in words.
fn differing(mine: &Parts, was: &Parts, link: Option<&Link>) -> Vec<Value> {
    let gone = was.keys().filter(|part| !mine.contains_key(*part));
    let mut found = Vec::new();
    for part in mine.keys().chain(gone) {
        let known = part != "lessons" && !part.starts_with("other:");
        let (yours, theirs) = (mine.get(part), was.get(part));
        if !known || yours == theirs {
            continue;
        }
        if let Some(name) = part.strip_prefix("prompt:")
            && [mine, was]
                .iter()
                .any(|side| !side.contains_key(&format!("rule:{name}")))
        {
            continue;
        }
        // The library has a newer text than the one this bot answered, which yours would take out.
        let newer = link.is_some_and(|l| !l.proposed && l.base.get(part) != theirs);
        found.push(json!({
            "part": part, "title": words::title(part), "newer": newer,
            "yours": words::value(part, yours), "theirs": words::value(part, theirs),
        }));
    }
    found
}

/// The parts `--parts` names, put in `file`.
fn picked(call: &Call, differ: &[Value], mine: &Parts, file: &mut Value) -> Result<(), Failure> {
    let given = call.values.value("parts").unwrap_or_default();
    let separates = |c: char| c == ',' || c.is_whitespace();
    let mut rest = given.trim_matches(separates);
    let all: Vec<&str> = differ.iter().filter_map(|d| d["part"].as_str()).collect();
    while !rest.is_empty() {
        // By the parts there are, as a rule's name may have a comma in it.
        let ends = |part: &&&str| {
            let after = rest.strip_prefix(**part).map(str::trim_start);
            after.is_some_and(|after| after.is_empty() || after.starts_with(','))
        };
        let Some(part) = all.iter().filter(ends).max_by_key(|part| part.len()) else {
            return Err(Failure::usage(format!(
                "{rest} is no part that differs; those are: {}",
                all.join(", ")
            )));
        };
        parts::put(file, part, mine);
        rest = rest[part.len()..].trim_start_matches(separates);
    }
    Ok(())
}

pub fn propose(call: &Call) -> Said {
    let unread = || Failure::internal("your change could not be compared");
    if call.values.given("check") {
        let library = Library::open(call)?;
        let main = library.repo.main().ok_or_else(unread)?;
        let draft = drafted(call, &library, &library.repo, &main)?;
        let out = &draft.out;
        let id = compare::id(&library.repo, &out.main, &out.mine).ok_or_else(unread)?;
        let files =
            compare::shown(&library.repo, &out.main, &out.mine).map_err(Failure::internal)?;
        let listed = draft.parts.iter().map(|p| {
            let text = |key: &str| p[key].as_str().unwrap_or("nothing").replace('\n', " / ");
            format!(
                "  {}  yours: {}; the library's: {}",
                text("part"),
                text("yours"),
                text("theirs")
            )
        });
        let listed: Vec<String> = listed.collect();
        let name = draft.bot["name"].as_str().unwrap_or_default();
        let text = format!(
            "What differs, to pick from with --parts:\n{}\n\nWhat would leave this Mac:\n{}\n\nNot in it: its memory, chats, reports and readings, its permission mode, keys, Slack and project.\nTo send exactly this, say the same with --seen {id} --why \"...\" in place of --check: mesa library propose-bot {name}\nWhoever can open the library can read it, for good.",
            listed.join("\n"),
            compare::words(&files)
        );
        let data = json!({"bot": name, "item": draft.item, "company": library.state.name,
            "new": out.main.is_empty(), "parts": draft.parts, "lessons": draft.file["lessons"],
            "files": files, "id": id});
        return Ok((data, text));
    }
    person_only("Proposing a bot to a company library")?;
    crate::library::take::take(call)?;
    let desk = Desk::open(call)?;
    let main = desk.repo.main().ok_or_else(unread)?;
    let library = Library::open(call)?;
    let draft = drafted(call, &library, &desk.repo, &main)?;
    let mut link = draft.link.unwrap_or_else(|| Link {
        bot: draft.bot["id"].as_str().unwrap_or_default().into(),
        start: library.state.start.clone(),
        item: draft.item.clone(),
        proposed: true,
        ..Link::default()
    });
    if link.proposed {
        (link.base, link.placed) = (parts::of(&draft.file), draft.placed);
    }
    send(call, &desk, &draft.out, &main, |number| {
        (link.sent, link.stands) = (Some(number), None);
        link::save(call, &link)
    })
}
