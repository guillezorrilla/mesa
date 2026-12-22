//! `mesa library start`: a private repository at the company's host with the rules that ask for a second
//! person, its first version signed for by nobody but named by its commit id, and this Mac in it. Where
//! the host does not have the rules in force, nothing is started.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::content::File;
use crate::library::desk::failed;
use crate::library::host::{Host, Refusal};
use crate::library::invitation::Invitation;
use crate::library::own_key::OwnKey;
use crate::library::people::{self, Person};
use crate::library::place::{Place, remove};
use crate::library::roles::{PARTS, Role};

const NAME: &str = "mesa-library";

pub fn start(call: &Call) -> Result<(Value, String), Failure> {
    if let Some(state) = Place::here(call).joined()? {
        let message = format!(
            "this profile is in {}'s library already; a profile has one",
            state.name
        );
        return Err(Failure::usage(message));
    }
    let name = call.flag("name");
    let about = format!("version: 1\nname: {}\n", json!(name));
    crate::library::content::name(&about).map_err(|_| {
        Failure::usage("--name is the company's name, in at most 60 plain characters")
    })?;
    let repository = call.values.value("repository").unwrap_or(NAME);
    let url = format!("https://github.com/{}/{repository}", call.arg("company"));
    let at = crate::library::host::place(&url).map_err(Failure::usage)?;
    let me = Host::GitHub.me().map_err(failed)?;
    let free = || {
        let message = format!(
            "{} needs a paid GitHub plan: Team or Enterprise for an organisation, Pro for a personal account. On the free plan GitHub cannot make a second person approve each change of a private repository. Move it to a paid plan, then try again. Nothing was started.",
            at.owner
        );
        Failure::new("host_plan", message)
    };
    if at.plan(&me).as_deref() == Some("free") {
        return Err(free());
    }
    let key = OwnKey::here(call).made()?;
    at.repository_for(&me).map_err(Failure::usage)?;
    let rules = at
        .prepare_rules()
        .map_err(|refusal: Refusal| match refusal.status {
            Some(403) if refusal.said.contains("Upgrade") => free(),
            _ => failed(refusal),
        })?;
    let owner = Person {
        key: Some(key),
        ..Person::new(me.clone(), Role::Owner, PARTS.to_vec())
    };
    let file = |path: &str, text: String| File {
        path: path.into(),
        executable: false,
        bytes: text.into_bytes(),
    };
    let files = [
        file("library.yaml", about),
        file("people", people::written(&[owner])),
    ];
    let trial = Place::here(call).trial();
    let first = crate::library::take::copy(&trial).and_then(|repo| {
        let tree = repo.entries(&files).and_then(|all| repo.tree_of(&all));
        let commit = tree.and_then(|tree| repo.commit(&tree, None, "Start the library\n", &me));
        let commit =
            commit.ok_or_else(|| Failure::internal("git could not write the first version"))?;
        repo.send(&url, &commit, "refs/heads/main")
            .map_err(Failure::internal)?;
        Ok(commit)
    });
    let _ = remove(&trial.dir);
    let first = first?;
    at.enforce(rules).map_err(|why| {
        let message = format!(
            "no library was started: {why}. Delete {}/{} on GitHub before you try again.",
            at.owner, at.name
        );
        Failure::new("host_rules", message)
    })?;
    let invitation = Invitation {
        url,
        start: first,
        name: name.into(),
        from: Some(me.login),
    };
    let (joined, _) = crate::library::join::enter(call, &invitation, true)?;
    let data = json!({"started": true, "repository": joined["repository"], "name": joined["name"], "owner": joined["owner"], "state": joined["state"]});
    let text = format!(
        "{name}'s library is ready, in the private repository {}/{}. Every change to what is shared needs a second person, you too.\nNext: mesa library invite <GitHub name> --role admin",
        at.owner, at.name
    );
    Ok((data, text))
}
