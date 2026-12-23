//! `mesa library start`: a private repository at the company's host, its first version, which the
//! invitation names by its commit id, and this Mac in it. Changes are pull requests there, and Mesa asks
//! the host to ask for one approval; with `--signed` two people sign each change, and nothing is started
//! where the host does not have the rules for that in force.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::host::{Account, Host, Place as At, Refusal};
use crate::library::people::desk::failed;
use crate::library::people::roles::{PARTS, Role};
use crate::library::people::{self, Person};
use crate::library::place::{Place, State};
use crate::library::setup::invitation::Invitation;
use crate::library::signing::own_key::OwnKey;
use crate::library::versions::content::File;
use crate::library::versions::folder::remove;
use crate::library::way::Way;

const NAME: &str = "mesa-library";

/// Refuses where this profile has a library already.
pub fn none_yet(call: &Call) -> Result<(), Failure> {
    Place::here(call).joined()?.map_or(Ok(()), |state| {
        let message = format!(
            "this profile is in {}'s library already; a profile has one",
            state.name
        );
        Err(Failure::usage(message))
    })
}

/// The Skills ready to share in the repository `--from` names, which stays as it is.
fn brought(call: &Call) -> Result<Vec<File>, Failure> {
    let Some(from) = call.values.value("from") else {
        return Ok(Vec::new());
    };
    crate::library::setup::found::read(call, from, |_, found| {
        let files: Vec<File> = found.ready().flat_map(|s| s.files.clone()).collect();
        match files.is_empty() {
            true => Err(Failure::usage(format!(
                "{} holds no skill that is ready to share",
                found.at.repository()
            ))),
            false => Ok(files),
        }
    })
}

pub fn start(call: &Call) -> Result<(Value, String), Failure> {
    none_yet(call)?;
    let name = call.flag("name");
    let about = crate::library::versions::content::about(name, &[]).ok_or_else(|| {
        Failure::usage("--name is the company's name, in at most 60 plain characters")
    })?;
    let repository = call.values.value("repository").unwrap_or(NAME);
    let host = match call.values.value("host") {
        None | Some("github") => Host::GitHub,
        Some("bitbucket") => Host::Bitbucket,
        Some(_) => return Err(Failure::usage("--host is github or bitbucket")),
    };
    let url = format!(
        "https://{}/{}/{repository}",
        host.site(),
        call.arg("company")
    );
    let at = crate::library::host::place(&url).map_err(Failure::usage)?;
    let way = if call.values.given("signed") {
        if host != Host::GitHub {
            let message = "signed approvals are for a library at GitHub; leave --signed out";
            return Err(Failure::usage(message));
        }
        Way::Signed
    } else {
        Way::PullRequests
    };
    let me = host.me().map_err(failed)?;
    if call.values.given("look") {
        let repository = at.repository();
        let text = format!(
            "{} would make the private repository {repository}. Nothing was made.",
            me.login
        );
        let data = json!({"started": false, "host": host.name(), "account": me.login,
            "repository": repository});
        return Ok((data, text));
    }
    let brought = brought(call)?;
    let (rules, people) = match way {
        Way::PullRequests => {
            at.repository_for(&me, way).map_err(Failure::usage)?;
            (None, None)
        }
        Way::Signed => {
            let (rules, owner) = two_people(call, &at, &me)?;
            (Some(rules), Some(people::written(&[owner])))
        }
    };
    let mut files = vec![File::text("library.yaml", about)];
    files.extend(brought);
    files.extend(people.map(|people| File::text("people", people)));
    let trial = Place::here(call).trial();
    let first = crate::library::versions::take::copy(&trial).and_then(|repo| {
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
    let asks = match rules {
        None => at.ask_approval(),
        Some(rules) => {
            at.enforce(rules).map_err(|why| {
                let message = format!(
                    "no library was started: {why}. Delete {}/{} on GitHub before you try again.",
                    at.owner, at.name
                );
                Failure::new("host_rules", message)
            })?;
            (true, String::new())
        }
    };
    let invitation = Invitation {
        url,
        start: first,
        name: name.into(),
        from: Some(me.login),
    };
    let (link, repository, access) = (invitation.link(), at.repository(), at.access_page());
    if way == Way::Signed {
        let (mut joined, _) = crate::library::setup::join::enter(
            call,
            &invitation,
            crate::library::setup::join::By::Person,
        )?;
        let data = json!({
            "started": true, "host": host.name(), "repository": joined["repository"], "name": joined["name"],
            "way": way, "owner": joined["owner"], "state": joined["state"].take(),
        });
        let text = format!(
            "{name}'s library is ready, in the private repository {repository}. Every change to what is shared needs a second person, you too.\nNext: mesa library invite <GitHub name> --role admin"
        );
        return Ok((data, text));
    }
    let mut data = begun(call, &invitation, Some(asks.0))?;
    data["said"] = json!(asks.1);
    let warning = match (asks.0, &*asks.1) {
        (true, _) => String::new(),
        (false, "") => format!("\n! {}", no_approval(host, true)),
        (false, said) => format!("\n! {} GitHub said: {said}", no_approval(host, true)),
    };
    let text = format!(
        "{name}'s library is ready, in the private repository {repository}. A change is a pull request there, and what is merged reaches every Mac.{warning}\nNext: give people access at {access}, and send them this:\n{link}"
    );
    Ok((data, text))
}

/// This Mac in the library of `invitation` as whoever began it there: what the app and the CLI say of it.
pub fn begun(call: &Call, invitation: &Invitation, asks: Option<bool>) -> Result<Value, Failure> {
    let at = crate::library::host::place(&invitation.url).map_err(Failure::usage)?;
    let (joined, _) = crate::library::setup::join::enter(
        call,
        invitation,
        crate::library::setup::join::By::Person,
    )?;
    let state = started_here(call, asks)?;
    Ok(json!({
        "started": true, "host": at.host.name(), "repository": joined["repository"], "name": joined["name"],
        "way": state.way, "skills": joined["skills"], "state": state, "invitation": invitation.link(),
        "access": at.access_page(), "approvalRule": approval_rule(at.host),
    }))
}

/// The state with this person as who started the library, and whether its host `asks` for an approval.
pub fn started_here(call: &Call, asks: Option<bool>) -> Result<State, Failure> {
    let place = Place::here(call);
    place.alone(|| {
        let mut state = place.require()?;
        (state.started, state.asks_approval) = (true, asks);
        place.save(&state)?;
        Ok(state)
    })?
}

/// What everyone in a library reads for as long as it is so, and whoever `started` it how to change it.
pub fn no_approval(host: Host, started: bool) -> String {
    let name = host.name();
    let then = match started {
        true => approval_rule(host).to_owned(),
        false => format!("Whoever set up the library can change that on {name}."),
    };
    format!(
        "{name} does not ask for an approval in this repository, so one person alone can change a skill on every Mac. {then}"
    )
}

/// What a person sets at the host so that every change needs an approval.
pub fn approval_rule(host: Host) -> &'static str {
    match host {
        Host::GitHub => {
            "Add a rule for the branch main there that requires a pull request with one approval; for a private repository that needs a paid plan."
        }
        Host::Bitbucket => {
            "In the repository's settings there, for the branch main: let nobody write to it directly, ask for one approval, reset approvals when the source branch changes, and prevent a merge with unresolved merge checks. That needs the Premium plan, and without it Bitbucket only warns."
        }
    }
}

/// What a library with signed approvals has before its first version: a repository whose rules, by their
/// id not in force yet, ask for a second person, and its owner with their key. Nothing is started where
/// the host has no such rules.
fn two_people(call: &Call, at: &At, me: &Account) -> Result<(u64, Person), Failure> {
    let free = || {
        let message = format!(
            "{} needs a paid GitHub plan: Team or Enterprise for an organisation, Pro for a personal account. On the free plan GitHub cannot make a second person approve each change of a private repository. Move it to a paid plan, then try again. Nothing was started.",
            at.owner
        );
        Failure::new("host_plan", message)
    };
    if at.plan(me).as_deref() == Some("free") {
        return Err(free());
    }
    let key = OwnKey::here(call).made()?;
    at.repository_for(me, Way::Signed).map_err(Failure::usage)?;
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
    Ok((rules, owner))
}
