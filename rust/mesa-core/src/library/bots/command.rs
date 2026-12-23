//! `mesa library bots`, `bot` and the others about the company's bots: what the library has, and which part
//! answers each command.

use serde_json::{Value, json};

use crate::bots::record::avatar;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::bots::link::{self, Link};
use crate::library::bots::shelf::{self, Shelved};
use crate::library::bots::{accept, install, propose};
use crate::library::company;
use crate::library::people::staff::Said;
use crate::library::place::{Place, State};
use crate::library::repo::Repo;
use crate::profile::context::person_only;

/// The library this profile uses, with its bots and those of this Mac that came from it.
pub struct Library {
    pub config: Value,
    pub state: State,
    pub repo: Repo,
    pub shelf: Vec<Shelved>,
    pub links: Vec<Link>,
}

impl Library {
    pub fn open(call: &Call) -> Result<Library, Failure> {
        crate::profile::managed::rules::on("bots.enabled")?;
        let place = Place::here(call);
        let state = company::in_use(&place)?.ok_or_else(|| {
            Failure::new("not_found", "this profile has not joined a company library")
        })?;
        let repo = crate::library::versions::take::copy(&place)?;
        Ok(Library {
            config: crate::profile::config::opened(call)?,
            shelf: shelf::read(&repo, &state)?,
            links: link::all(call, &state.start)?,
            repo,
            state,
        })
    }

    pub fn shelved(&self, name: &str) -> Result<&Shelved, Failure> {
        self.shelf.iter().find(|s| s.name == name).ok_or_else(|| {
            let message = format!(
                "{} has no bot {name}; see mesa library bots",
                self.state.name
            );
            Failure::new("not_found", message)
        })
    }
}

pub fn answer(call: &Call) -> Said {
    match call.name.as_str() {
        "library bot" => install::look(call),
        "library install" => {
            person_only("Installing a company bot")?;
            install::install(call)
        }
        "library improvements" => accept::improvements(call),
        "library accept" => {
            person_only("Letting a bot do more")?;
            accept::accept(call)
        }
        "library leave-out" => {
            person_only("Answering for your bot")?;
            accept::leave_out(call)
        }
        "library propose-bot" => propose::propose(call),
        _ => bots(call),
    }
}

fn bots(call: &Call) -> Said {
    let library = Library::open(call)?;
    let here = store::list(call)?;
    let at = crate::library::host::place(&library.state.url).ok();
    let taken = avatar::taken(&here);
    let taken: Vec<&str> = taken.iter().map(String::as_str).collect();
    let mut rows = Vec::new();
    for shelved in &library.shelf {
        let mut row = shelved.row();
        let links = library.links.iter();
        let mine = links.filter(|l| l.item == shelved.name && !l.proposed && !l.gone);
        let mine = mine.filter_map(|l| store::by_id(&here, &json!(l.bot)));
        row["avatar"] = json!(avatar::pick(&shelved.name, &taken));
        row["installed"] = mine.map(|bot| bot["name"].clone()).collect();
        rows.push(row);
    }
    let sent = library.links.iter().filter_map(|link| {
        let bot = store::by_id(&here, &json!(link.bot))?;
        let number = link.sent?;
        let url = at.as_ref().map(|at| at.pull_page(number));
        Some(json!({"bot": bot["name"], "number": number, "stands": link.stands, "url": url}))
    });
    let sent: Vec<Value> = sent.collect();
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut lines = vec![
        "Nothing of these runs until you install it and switch it on, and it runs on your plan."
            .to_owned(),
    ];
    for row in &rows {
        let suggested = if row["suggested"] == true {
            " (suggested)"
        } else {
            ""
        };
        let installed = row["installed"].as_array().into_iter().flatten().map(text);
        let installed: Vec<String> = installed.collect();
        let installed = match installed.is_empty() {
            true => String::new(),
            false => format!(", here as {}", installed.join(" and ")),
        };
        lines.push(format!("{}{suggested}{installed}", text(&row["name"])));
        let purpose = text(&row["purpose"]);
        lines.extend(purpose.lines().next().map(|line| format!("  {line}")));
        for wake in row["wakes"].as_array().into_iter().flatten() {
            lines.push(format!(
                "  {}: {}",
                text(&wake["name"]),
                text(&wake["when"])
            ));
        }
        let skills = row["skills"].as_array().into_iter().flatten().map(text);
        let skills: Vec<String> = skills.collect();
        if !skills.is_empty() {
            lines.push(format!("  Skills: {}", skills.join(", ")));
        }
        lines.extend(row["problem"].as_str().map(|p| format!("  ! {p}")));
    }
    if rows.is_empty() {
        lines = vec![format!("{} has no bots yet", library.state.name)];
    }
    let data = json!({"company": library.state.name, "bots": rows, "sent": sent});
    Ok((data, lines.join("\n")))
}
