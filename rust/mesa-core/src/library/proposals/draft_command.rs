//! `mesa library change`, `diff` and `drop`: a person's own copy of a company Skill made, compared with
//! the library's, and given up. A session may write one, which this Mac uses only once a person says so.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::people::staff::Said;
use crate::library::place::{Place, State};
use crate::library::proposals::compare;
use crate::library::proposals::draft::{self, Draft, Drafts};
use crate::library::repo::{Entry, Repo};
use crate::library::versions::content::{self, File};
use crate::library::versions::folder;
use crate::library::versions::ledger::item;
use crate::library::versions::take::copy;
use crate::skills::service::shipped;

/// A person's copy beside the library's text, ready to compare or send.
pub struct OwnCopy {
    pub draft: Draft,
    /// The Skill's files in the commit of the main branch it was compared with, and theirs.
    pub main: Vec<Entry>,
    pub mine: Vec<Entry>,
    /// Whether the version in use changed after it was made.
    pub behind: bool,
}

impl OwnCopy {
    /// Of the Skill `call` names, beside its text in `commit`.
    pub fn found(
        call: &Call,
        repo: &Repo,
        state: &State,
        commit: &str,
    ) -> Result<OwnCopy, Failure> {
        let name = skill(call)?;
        let drafts = Drafts::of(&Place::here(call), state);
        let draft = drafts.find(name).ok_or_else(|| {
            let message =
                format!("you have no copy of {name}; make one with mesa library change {name}");
            Failure::new("not_found", message)
        })?;
        let mine = placed(name, folder::read(&drafts.text(name))?);
        let mine = repo.entries(&mine);
        Ok(OwnCopy {
            behind: drafts.behind(name, &draft::shared(repo, state, name)?)?,
            main: draft::of_skill(name, &repo.sure_tree(commit).map_err(Failure::internal)?),
            mine: mine.ok_or_else(|| Failure::internal("git could not keep your copy"))?,
            draft,
        })
    }

    /// The id of exactly what a person read: the library's text and theirs.
    pub fn id(&self, repo: &Repo) -> Option<String> {
        compare::id(repo, &self.main, &self.mine)
    }
}

/// `files` of a Skill's folder as the library has them, with their whole paths.
fn placed(name: &str, mut files: Vec<File>) -> Vec<File> {
    for file in &mut files {
        file.path = format!("skills/{name}/{}", file.path);
    }
    files
}

pub fn skill(call: &Call) -> Result<&str, Failure> {
    let name = call.arg("skill");
    if content::slug(name) {
        return Ok(name);
    }
    Err(Failure::usage(
        "a skill's name is of lower-case letters, digits and hyphens",
    ))
}

/// `mine` beside the library's text that this Mac uses, `shared`, and the id of both.
struct Beside {
    shared: Vec<Entry>,
    mine: Vec<Entry>,
    id: String,
}

fn beside(repo: &Repo, shared: &[File], name: &str, mine: &[File]) -> Option<Beside> {
    let shared = repo.entries(&placed(name, shared.to_vec()))?;
    let mine = repo.entries(&placed(name, mine.to_vec()))?;
    let id = compare::id(repo, &shared, &mine)?;
    Some(Beside { shared, mine, id })
}

/// Refuses `mine` where the version in use could not hold it in place of its Skill `name`.
fn holds(repo: &Repo, state: &State, name: &str, mine: &[File]) -> Result<(), Failure> {
    let unread = || Failure::internal("the library's files do not read");
    let mut all = state.ledger.files(repo, &state.version.commit);
    if let Ok(all) = &mut all {
        all.retain(|e| item(&e.path) != format!("skills/{name}"));
    }
    let mut files = repo
        .files(&all.map_err(Failure::internal)?)
        .ok_or_else(unread)?;
    files.extend(placed(name, mine.to_vec()));
    let why = if mine.is_empty() {
        Some(format!("{name} has no file"))
    } else {
        content::refusal(&files, &shipped()?)
    };
    why.map_or(Ok(()), |why| {
        Err(Failure::usage(format!("a library cannot hold this: {why}")))
    })
}

pub fn change(call: &Call) -> Said {
    let name = skill(call)?;
    let from = call.values.value("from");
    let older = crate::library::proposals::take_back::version(call, "at")?;
    if from.is_some() && older.is_some() {
        return Err(Failure::usage("give --from or --at, not both"));
    }
    let text = call
        .values
        .value("text")
        .map(|text| (call.values.value("file"), text));
    let edit = match text {
        Some((Some(file), text)) if from.is_none() && older.is_none() => Some((file, text)),
        None if !call.values.given("file") => None,
        _ => {
            return Err(Failure::usage(
                "give --file and --text together, and nothing else",
            ));
        }
    };
    let person = crate::profile::context::window_id().is_none();
    let place = Place::here(call);
    let repo = copy(&place)?;
    let (path, off) = place.alone(|| {
        let state = place.require()?;
        let drafts = Drafts::of(&place, &state);
        let old = drafts.find(name);
        if !person && old.as_ref().is_some_and(|d| d.used) {
            let message = format!(
                "this Mac's person uses their own copy of {name}, which a session does not replace"
            );
            return Err(Failure::usage(message));
        }
        if let (true, true, Some(old)) = (person, edit.is_some(), &old)
            && drafts.unread(old)?
        {
            let message = format!(
                "your copy of {name} is not in use as it is now; read it first with mesa library diff {name} --to-use"
            );
            return Err(Failure::usage(message));
        }
        let shared = draft::shared(&repo, &state, name)?;
        if shared.is_empty() && old.is_none() && from.is_none() && older.is_none() {
            let message = format!(
                "{} has no skill {name}; give the folder of a new one with --from",
                state.name
            );
            return Err(Failure::new("not_found", message));
        }
        let mut mine = match (from, older, &old) {
            (Some(dir), ..) => folder::read(std::path::Path::new(dir))?,
            (_, Some(number), _) => draft::earlier(&repo, &state, number, name)?,
            // A save starts from what is in use, which is what its person sees in the editor.
            (_, _, Some(old)) if edit.is_some() && old.used => folder::read(&drafts.in_use(name))?,
            (_, _, Some(_)) => folder::read(&drafts.text(name))?,
            _ => shared.clone(),
        };
        if let Some((path, text)) = edit {
            let file = mine.iter_mut().find(|f| f.path == path);
            let file = file
                .ok_or_else(|| Failure::new("not_found", format!("{name} has no file {path}")))?;
            file.bytes = text.as_bytes().to_vec();
        }
        if let Some(seen) = call.values.value("seen")
            && beside(&repo, &shared, name, &mine).map(|b| b.id).as_deref() != Some(seen)
        {
            let message = format!(
                "your copy of {name}, or the library, changed since you read it; read it again with mesa library diff {name} --to-use"
            );
            return Err(Failure::usage(message));
        }
        holds(&repo, &state, name, &mine)?;
        let draft = Draft {
            name: name.into(),
            used: person,
            sent: old.as_ref().and_then(|d| d.sent),
            stands: old.as_ref().and_then(|d| d.stands),
        };
        if edit.is_some() && old.is_some() {
            drafts.put(&draft, &folder::read(&drafts.base(name))?, &mine)?;
        } else if from.is_some() || older.is_some() || old.is_none() {
            drafts.put(&draft, &shared, &mine)?;
        }
        if person {
            drafts.uses(&draft, &mine)?;
        }
        place.link_skills(&state)?;
        let path = drafts.text(name).display().to_string();
        Ok((path, state.off.iter().any(|s| s == name)))
    })??;
    if !person {
        crate::library::versions::news::drafted(call, name);
    }
    let used = if !person {
        "It is not in use until this Mac's person has read it and says so: mesa library diff --to-use, then mesa library change."
    } else if off {
        "The skill is switched off on this Mac, your copy too."
    } else {
        "This Mac uses it as it is now, in place of the library's. After you edit it, run this again."
    };
    let text = format!("your copy of {name}: {path}\n{used} Nothing was sent.");
    Ok((json!({"name": name, "path": path, "used": person}), text))
}

const BEHIND: &str =
    "\n! The library's text changed after you made your copy, and yours would take that out again.";

pub fn diff(call: &Call) -> Said {
    let place = Place::here(call);
    let state = place.require()?;
    let repo = copy(&place)?;
    let unread = || Failure::internal("your copy could not be compared");
    let main = repo.main().ok_or_else(unread)?;
    let own = OwnCopy::found(call, &repo, &state, &main)?;
    let name = &own.draft.name;
    // To use it, the text this Mac has counts, and not one in main that it may have refused.
    let to_use = call.values.given("to-use");
    let (theirs, mine, id) = if to_use {
        let shared = draft::shared(&repo, &state, name)?;
        let mine = folder::read(&Drafts::of(&place, &state).text(name))?;
        let b = beside(&repo, &shared, name, &mine).ok_or_else(unread)?;
        (b.shared, b.mine, b.id)
    } else {
        let id = own.id(&repo).ok_or_else(unread)?;
        (own.main, own.mine, id)
    };
    let files = compare::shown(&repo, &theirs, &mine).map_err(Failure::internal)?;
    let mut data = row(&repo, &place, &state, &own.draft)?;
    data["files"] = json!(files);
    data["id"] = json!(id);
    let text = if files.is_empty() {
        format!("your copy of {name} is the library's, word for word")
    } else {
        format!(
            "{}{}\n\n{}",
            compare::words(&files),
            if own.behind { BEHIND } else { "" },
            if to_use {
                format!("To use exactly this: mesa library change {name} --seen {id}")
            } else {
                format!(
                    "To send exactly this: mesa library propose {name} --seen {id} --why \"...\"\nWhoever can open the library can read it, for good."
                )
            },
        )
    };
    Ok((data, text))
}

/// A draft as the app and `mesa library status` show it.
pub fn row(repo: &Repo, place: &Place, state: &State, draft: &Draft) -> Result<Value, Failure> {
    let shared = draft::shared(repo, state, &draft.name)?;
    let drafts = Drafts::of(place, state);
    Ok(json!({
        "name": draft.name, "used": draft.used, "unread": drafts.unread(draft)?, "sent": draft.sent, "stands": draft.stands,
        "url": draft.sent.and_then(|n| Some(crate::library::host::place(&state.url).ok()?.pull_page(n))),
        "behind": drafts.behind(&draft.name, &shared)?,
        "new": shared.is_empty(), "path": drafts.text(&draft.name),
    }))
}

pub fn drop(call: &Call) -> Said {
    let name = skill(call)?;
    let place = Place::here(call);
    let sent = place.alone(|| {
        let state = place.require()?;
        let drafts = Drafts::of(&place, &state);
        let draft = drafts
            .find(name)
            .ok_or_else(|| Failure::new("not_found", format!("you have no copy of {name}")))?;
        drafts.drop(name)?;
        place.link_skills(&state)?;
        Ok::<_, Failure>(draft.sent)
    })??;
    let open = sent.map_or(String::new(), |n| {
        format!(" Proposal {n} stays with whoever may approve it.")
    });
    let text = format!("your copy of {name} is gone; this Mac uses the library's.{open}");
    Ok((json!({"name": name, "dropped": true, "sent": sent}), text))
}
