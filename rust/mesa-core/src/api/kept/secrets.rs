//! Secret values a person saved: variables that hold a credential, and what they typed in a
//! request's Authorization. The library's own file keeps those variables blank.
use super::sealed::{Store, Use};
use crate::api::{Library, Pair, Workspace, store};
use crate::cli::output::Failure;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

/// No agent's own shell gets these, in a Mesa session or outside one.
fn person() -> Result<(), Failure> {
    if crate::profile::context::agent_shell() {
        return Err(Failure::usage(
            "Saved secret values are for a person: use the app, or a terminal outside an agent.",
        ));
    }
    Ok(())
}

/// By the ID of a collection or environment, then by name. A repeated name has a value per row.
type Variables = BTreeMap<String, BTreeMap<String, Vec<String>>>;
/// By the ID of a request or collection, then by the app's own key for a sign-in and its origin.
type Typed = BTreeMap<String, BTreeMap<String, Value>>;

const LARGEST: usize = 64 << 10;
const MOST: usize = 4096;

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Held {
    #[serde(default)]
    variables: Variables,
    /// Those of an import's undo, before and after it, for the library revision that has it.
    #[serde(default)]
    undo: (u64, Vec<Variables>),
    /// By workspace.
    #[serde(default)]
    auth: BTreeMap<String, Typed>,
}

fn owners(workspaces: &mut [Workspace]) -> impl Iterator<Item = (&String, &mut Vec<Pair>)> {
    workspaces.iter_mut().flat_map(|w| {
        let collections = w.collections.iter_mut().map(|c| (&c.id, &mut c.variables));
        let environments = w.environments.iter_mut().map(|e| (&e.id, &mut e.variables));
        collections.chain(environments)
    })
}

/// What a save moves out of the library.
pub(in crate::api) struct Taken {
    variables: Variables,
    undo: Vec<Variables>,
}

fn snapshots(library: &mut Library) -> impl Iterator<Item = &mut [Workspace]> {
    let undo = library.import_undo.iter_mut();
    let undo = undo.flat_map(|undo| &mut undo.destinations);
    undo.flat_map(|d| [&mut d.before, &mut d.draft])
        .map(std::slice::from_mut)
}

/// Blanks each credential in the library's variables and hands them back.
pub(in crate::api) fn take(store: &Store, library: &mut Library) -> Result<Taken, Failure> {
    let mut private = store::private_variables(&library.workspaces)?;
    if store.file.exists() {
        person()?;
        // Once kept here, a value stays here until a person clears it, whatever uses it now.
        let held: Held = store.read(Use::Secrets)?;
        private.extend(
            held.variables
                .into_iter()
                .flat_map(|(id, own)| own.into_keys().map(move |key| (id.clone(), key))),
        );
    }
    let mut undo = vec![];
    for snapshot in snapshots(library) {
        private.extend(store::private_variables(snapshot)?);
        undo.push(blank(snapshot, &private));
    }
    Ok(Taken {
        variables: blank(&mut library.workspaces, &private),
        undo,
    })
}

fn blank(workspaces: &mut [Workspace], private: &HashSet<(String, String)>) -> Variables {
    let mut taken = Variables::new();
    for (id, rows) in owners(workspaces) {
        let mut own: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for row in rows {
            let key = row.key.trim().to_owned();
            if private.contains(&(id.clone(), key.clone())) {
                let value = match store::placeholder(&row.value) {
                    true => String::new(),
                    false => std::mem::take(&mut row.value),
                };
                own.entry(key).or_default().push(value);
            }
        }
        own.retain(|_, values| values.iter().any(|value| !value.is_empty()));
        if !own.is_empty() {
            taken.insert(id.clone(), own);
        }
    }
    taken
}

fn ids(workspaces: &[Workspace]) -> HashSet<&str> {
    let ids = workspaces.iter().flat_map(|w| {
        w.collections
            .iter()
            .flat_map(|c| c.requests.iter().map(|r| &r.id).chain([&c.id]))
    });
    ids.map(String::as_str).collect()
}

/// The items a save removes, by the IDs their sign-ins are under.
fn removed(old: &[Workspace], new: &[Workspace]) -> HashSet<String> {
    ids(old)
        .difference(&ids(new))
        .map(|id| (*id).to_owned())
        .collect()
}

/// Adds what `take` found before the library is written. What the save drops is still there if
/// that write fails, and is what this returns for `settle`.
pub(in crate::api) fn keep(
    store: &Store,
    taken: &Taken,
    old: &[Workspace],
    new: &Library,
) -> Result<Option<HashSet<String>>, Failure> {
    let undone = taken.undo.iter().all(BTreeMap::is_empty);
    if taken.variables.is_empty() && undone && !store.file.exists() {
        return Ok(None);
    }
    person()?;
    let gone = removed(old, &new.workspaces);
    let mut left = false;
    store.change(Use::Secrets, |held: &mut Held| {
        for (id, own) in &taken.variables {
            let kept = held.variables.entry(id.clone()).or_default();
            kept.extend(
                own.iter()
                    .map(|(key, values)| (key.clone(), values.clone())),
            );
        }
        held.undo = (new.revision, taken.undo.clone());
        left = held.variables != taken.variables
            || held
                .auth
                .values()
                .flat_map(BTreeMap::keys)
                .any(|id| gone.contains(id));
        Ok(())
    })?;
    Ok(left.then_some(gone))
}

/// Forgets what a written save cleared or removed. The library is saved by then, so a failure here
/// leaves an old value encrypted until the next save.
// shortcut: a removal saved while the secret store was locked keeps its sign-in; compare with the
// whole library when unsaved requests are told apart from removed ones.
pub(in crate::api) fn settle(store: &Store, taken: Taken, gone: &HashSet<String>) {
    let _ = store.change(Use::Secrets, |held: &mut Held| {
        held.variables = taken.variables;
        for typed in held.auth.values_mut() {
            typed.retain(|owner, _| !gone.contains(owner));
        }
        Ok(())
    });
}

/// Puts the saved values back in their variables, for a person's own eyes.
pub(in crate::api) fn fill(store: &Store, library: &mut Library) {
    if !store.file.exists() {
        return;
    }
    let held = person().and_then(|()| store.read::<Held>(Use::Secrets));
    let Ok(held) = held else {
        library.secrets_unavailable = Some(true);
        return;
    };
    let (revision, undo) = held.undo;
    if revision == library.revision {
        for (snapshot, own) in snapshots(library).zip(&undo) {
            restore(snapshot, own);
        }
    }
    restore(&mut library.workspaces, &held.variables);
}

fn restore(workspaces: &mut [Workspace], kept: &Variables) {
    for (id, rows) in owners(workspaces) {
        let Some(own) = kept.get(id) else { continue };
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for row in rows {
            let key = row.key.trim();
            let Some(values) = own.get(key) else { continue };
            let nth = seen.entry(key.to_owned()).or_default();
            if row.value.is_empty()
                && let Some(value) = values.get(*nth)
            {
                row.value.clone_from(value);
            }
            *nth += 1;
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    workspace: String,
    /// Null forgets one.
    #[serde(default)]
    set: BTreeMap<String, BTreeMap<String, Option<Value>>>,
}

/// What a person typed in the Authorization of one workspace's requests.
pub(in crate::api) fn command(store: &Store, source: &str) -> Result<(Value, String), Failure> {
    let Input { workspace, set } = serde_json::from_str(source).map_err(|_| {
        Failure::usage("Pipe a workspace, and optionally what to set, as JSON on stdin.")
    })?;
    person()?;
    let mut held: Held = if set.is_empty() {
        store.read(Use::Secrets)?
    } else {
        store.change(Use::Secrets, |held: &mut Held| {
            let typed = held.auth.entry(workspace.clone()).or_default();
            for (owner, entries) in set {
                let own = typed.entry(owner).or_default();
                for (key, entry) in entries {
                    match entry {
                        Some(entry) if entry.to_string().len() > LARGEST => {
                            return Err(Failure::usage("This authorization is too large to save."));
                        }
                        Some(entry) => own.insert(key, entry),
                        None => own.remove(&key),
                    };
                }
            }
            typed.retain(|_, own| !own.is_empty());
            if typed.values().map(BTreeMap::len).sum::<usize>() > MOST {
                return Err(Failure::usage(
                    "This workspace holds too many saved authorizations.",
                ));
            }
            Ok(())
        })?
    };
    let auth = held.auth.remove(&workspace).unwrap_or_default();
    let count = auth.values().map(BTreeMap::len).sum::<usize>();
    Ok((
        json!({"auth":auth}),
        format!("{count} saved authorizations. Use --json to read them."),
    ))
}
