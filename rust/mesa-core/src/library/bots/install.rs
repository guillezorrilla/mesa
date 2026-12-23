//! `mesa library bot` and `mesa library install`: a company bot shown whole, and then made on this Mac from
//! exactly what was shown, with everything that acts switched off.

use serde_json::{Value, json};

use crate::bots::crew::{self, Crew};
use crate::bots::{store, transfer};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::bots::command::Library;
use crate::library::bots::improve::Here;
use crate::library::bots::link::{self, Link};
use crate::library::bots::parts;
use crate::library::bots::shelf::Shelved;
use crate::library::people::staff::Said;
use crate::shared::hash::sha256;

/// The bot `call` names with its file, and the name it would have here.
fn asked<'a>(
    call: &'a Call,
    library: &'a Library,
) -> Result<(&'a Shelved, &'a Value, &'a str), Failure> {
    let shelved = library.shelved(call.arg("name"))?;
    let file = shelved
        .file
        .as_ref()
        .map_err(|why| Failure::usage(format!("{} cannot be used here: {why}", shelved.name)))?;
    Ok((
        shelved,
        file,
        call.values.value("name").unwrap_or(&shelved.name),
    ))
}

pub fn look(call: &Call) -> Said {
    let library = Library::open(call)?;
    let (shelved, file, name) = asked(call, &library)?;
    let plan = transfer::plan(call, &library.config, file, name);
    let refused = plan.as_ref().err().map(|refused| refused.message.clone());
    let mut skipped = plan.map(|plan| plan.skipped).unwrap_or_default();
    let unknown = parts::of(file);
    let unknown = unknown
        .keys()
        .filter_map(|part| part.strip_prefix("other:"));
    skipped.extend(unknown.map(|field| format!("{field}: this Mesa does not know it")));
    let id = sha256(shelved.text.as_bytes());
    let mut text = transfer::whole(call, file, name, &skipped);
    text.push_str(&match &refused {
        Some(why) => format!("\n! {why}"),
        None => format!(
            "\nIt runs on your plan. To install exactly this: mesa library install {} --seen {id}",
            shelved.name
        ),
    });
    let mut data = shelved.row();
    data["company"] = json!(library.state.name);
    data["contents"] = file.clone();
    data["skipped"] = json!(skipped);
    data["refused"] = json!(refused);
    data["id"] = json!(id);
    Ok((data, text))
}

pub fn install(call: &Call) -> Said {
    crew::refuse_from_a_bot(&Crew::load(call)?, "installing a bot")?;
    let library = Library::open(call)?;
    let (shelved, file, name) = asked(call, &library)?;
    if call.values.value("seen") != Some(&sha256(shelved.text.as_bytes())) {
        return Err(Failure::usage(format!(
            "read the whole of it first with mesa library bot {}, and give the id it shows with --seen; nothing was installed",
            shelved.name
        )));
    }
    let plan = transfer::plan(call, &library.config, file, name)?;
    let (data, _) = transfer::made(call, &library.config, (file, name), &plan)?;
    let bot = store::get(call, name)?;
    let base = parts::of(file);
    let mut link = Link {
        bot: bot["id"].as_str().unwrap_or_default().into(),
        start: library.state.start.clone(),
        item: shelved.name.clone(),
        seen: shelved.blob.clone(),
        base,
        ..Link::default()
    };
    // One whose name was taken here has the bot's before it.
    let local = plan
        .rules
        .iter()
        .filter(|rule| rule.get("preset").is_none());
    let local = local.filter_map(|rule| rule["name"].as_str());
    for here in local {
        let theirs = here.strip_prefix(&format!("{name} "));
        let theirs =
            theirs.filter(|t| !link.base.contains_key(&format!("rule:{here}")) && !t.is_empty());
        link.rules
            .insert(theirs.unwrap_or(here).into(), here.into());
    }
    link.placed = Here::of(call, &library.config, &link, &bot)?.mine;
    link.placed
        .insert("lessons".into(), link.base["lessons"].clone());
    link::save(call, &link)?;
    crate::library::audit::bot(call, "library.bot_installed", &shelved.name, &[], "person");
    let mut text = format!(
        "installed {name}. Every rule is off, and it asks before it acts: switch on what you want in its Schedule. It runs on your plan."
    );
    for skipped in &plan.skipped {
        text.push_str(&format!("\nskipped {skipped}"));
    }
    Ok((data, text))
}
