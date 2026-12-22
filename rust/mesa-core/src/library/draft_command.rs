//! `mesa library change`, `diff` and `drop`: a person's own copy of a company Skill made, compared with
//! the library's, and given up. A session may write one, which this Mac uses only once a person says so.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::compare;
use crate::library::content::{self, File};
use crate::library::draft::{self, Draft, Drafts};
use crate::library::place::{Place, State};
use crate::library::repo::{Entry, Repo};
use crate::library::staff::Said;
use crate::library::take::{copy, shipped};

/// A person's copy, ready to compare or send.
pub struct Copy {
    pub draft: Draft,
    /// The library's files of the Skill in the version in use, and theirs.
    pub shared: Vec<File>,
    pub mine: Vec<File>,
}

impl Copy {
    /// The id of exactly this text, by which a person says what they read.
    pub fn id(&self, repo: &Repo) -> Option<String> {
        repo.tree_of(&repo.entries(&self.mine)?)
    }
}

/// `files` of a Skill's folder as the library has them, with their whole paths.
fn placed(name: &str, mut files: Vec<File>) -> Vec<File> {
    for file in &mut files {
        file.path = format!("skills/{name}/{}", file.path);
    }
    files
}

fn shared(place: &Place, name: &str) -> Result<Vec<File>, Failure> {
    draft::read(&place.dir.join("current/skills").join(name))
}

pub fn skill(call: &Call) -> Result<&str, Failure> {
    let name = call.arg("skill");
    if content::slug(name) {
        return Ok(name);
    }
    Err(Failure::usage(
        "a Skill's name is of lower-case letters, digits and hyphens",
    ))
}

/// The draft of the Skill `call` names.
pub fn found(call: &Call, place: &Place, state: &State) -> Result<Copy, Failure> {
    let name = skill(call)?;
    let drafts = Drafts::of(place, state);
    let draft = drafts.find(name).ok_or_else(|| {
        let message =
            format!("you have no copy of {name}; make one with mesa library change {name}");
        Failure::new("not_found", message)
    })?;
    Ok(Copy {
        draft,
        shared: placed(name, shared(place, name)?),
        mine: placed(name, draft::read(&drafts.text(name))?),
    })
}

/// Why a library may not hold `mine` in place of its Skill `name`.
fn refused(place: &Place, name: &str, mine: &[File]) -> Result<Option<String>, Failure> {
    let mut all = draft::read(&place.dir.join("current"))?;
    all.retain(|f| !f.path.starts_with(&format!("skills/{name}/")));
    all.extend(placed(name, mine.to_vec()));
    Ok(content::refusal(&all, &shipped()?))
}

pub fn change(call: &Call) -> Said {
    let name = skill(call)?;
    let from = call.values.value("from");
    let person = crate::profile::context::window_id().is_none();
    let place = Place::here(call);
    let drafts = place.alone(|| {
        let state = place.require()?;
        let drafts = Drafts::of(&place, &state);
        let old = drafts.find(name);
        if !person && old.as_ref().is_some_and(|d| d.used) {
            let message = format!(
                "this Mac's person uses their own copy of {name}, which a session does not replace"
            );
            return Err(Failure::usage(message));
        }
        let draft = Draft {
            name: name.into(),
            used: person,
            sent: old.as_ref().and_then(|d| d.sent),
        };
        let shared = shared(&place, name)?;
        match (from, &old) {
            (None, Some(_)) => drafts.save(&draft)?,
            (None, None) if shared.is_empty() => {
                let message = format!(
                    "{} has no Skill {name}; give the folder of a new one with --from",
                    state.name
                );
                return Err(Failure::new("not_found", message));
            }
            _ => {
                let mine = match from {
                    Some(dir) => draft::read(std::path::Path::new(dir))?,
                    None => shared.clone(),
                };
                if let Some(why) = refused(&place, name, &mine)? {
                    return Err(Failure::usage(format!("a library cannot hold this: {why}")));
                }
                drafts.put(&draft, &shared, &mine)?;
            }
        }
        place.link_skills(&state)?;
        Ok(drafts)
    })??;
    if !person {
        crate::library::news::drafted(call, name);
    }
    let at = drafts.text(name).display().to_string();
    let used = if person {
        "This Mac uses it from now on, in place of the library's."
    } else {
        "It is not in use until this Mac's person says so, with mesa library change."
    };
    let text = format!("your copy of {name}: {at}\n{used} Nothing was sent.");
    Ok((json!({"name": name, "path": at, "used": person}), text))
}

pub fn diff(call: &Call) -> Said {
    let place = Place::here(call);
    let state = place.require()?;
    let own = found(call, &place, &state)?;
    let repo = copy(&place)?;
    let unread = || Failure::internal("your copy could not be compared");
    let entries =
        |files: &[File]| -> Result<Vec<Entry>, Failure> { repo.entries(files).ok_or_else(unread) };
    let files = compare::shown(&repo, &entries(&own.shared)?, &entries(&own.mine)?);
    let files = files.map_err(Failure::internal)?;
    let id = own.id(&repo).ok_or_else(unread)?;
    let name = &own.draft.name;
    let mut data = row(&place, &state, &own.draft)?;
    data["files"] = json!(files);
    data["id"] = json!(id);
    let text = if files.is_empty() {
        format!("your copy of {name} is the library's, word for word")
    } else {
        let behind = if data["behind"] == true { BEHIND } else { "" };
        format!(
            "{}{behind}\n\nTo send exactly this: mesa library propose {name} --seen {id} --why \"...\"",
            compare::words(&files)
        )
    };
    Ok((data, text))
}

const BEHIND: &str =
    "\n! The library's text changed after you made your copy, and yours would take that out again.";

/// A draft as the app and `mesa library status` show it.
pub fn row(place: &Place, state: &State, draft: &Draft) -> Result<Value, Failure> {
    let shared = shared(place, &draft.name)?;
    let behind = Drafts::of(place, state).behind(&draft.name, &shared)?;
    let path = Drafts::of(place, state).text(&draft.name);
    Ok(json!({
        "name": draft.name, "used": draft.used, "sent": draft.sent, "behind": behind,
        "new": shared.is_empty(), "path": path,
    }))
}

pub fn drop(call: &Call) -> Said {
    let name = skill(call)?;
    let place = Place::here(call);
    place.alone(|| {
        let state = place.require()?;
        found(call, &place, &state)?;
        Drafts::of(&place, &state).drop(name)?;
        place.link_skills(&state)
    })??;
    let text = format!("your copy of {name} is gone; this Mac uses the library's");
    Ok((json!({"name": name, "dropped": true}), text))
}
