//! `mesa library propose`: a person's own copy sent for someone else to approve, as one commit after the
//! main branch that they signed with a touch. Everything every Mac refuses is refused here first, and so
//! is a text with a key in it, as whoever can open the library reads it for good.

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::people::Person;
use crate::library::people::desk::{Desk, failed};
use crate::library::people::roles::{self, Right, Role};
use crate::library::people::staff::Said;
use crate::library::place::Place;
use crate::library::proposals::compare;
use crate::library::proposals::draft::{Drafts, of_item};
use crate::library::proposals::draft_command::OwnCopy;
use crate::library::proposals::proposal::Proposal;
use crate::library::repo::Entry;
use crate::library::versions::check;
use crate::library::versions::content::{self, File};
use crate::library::way::Way;

/// A change ready to send: a Skill's folder, a bot's file or a note, beside what the main branch has of it.
pub struct Outgoing {
    pub name: String,
    /// Its path in the library, as `ledger::item` has it.
    pub item: String,
    pub main: Vec<Entry>,
    pub mine: Vec<Entry>,
    /// The proposal it was sent as before, which this one stands for.
    pub sent: Option<u64>,
    /// Why it would take out what is new in the library.
    pub behind: Option<String>,
    /// The command that shows what would be sent.
    pub look: String,
}

pub fn propose(call: &Call) -> Said {
    // The newest version first, as the change is one to that.
    crate::library::versions::take::take(call)?;
    let desk = Desk::open(call)?;
    // One commit from here on, whatever another process brings.
    let parent = desk.repo.main().ok_or_else(unwritten)?;
    let own = OwnCopy::found(call, &desk.repo, &desk.state, &parent)?;
    let name = own.draft.name.clone();
    let place = Place::here(call);
    let text = Drafts::of(&place, &desk.state).text(&name);
    let behind = own.behind.then(|| {
        format!(
            "the library's {name} changed after you made your copy, and yours would take that out again. Put what is new into your copy, and then make it one of the newest text: mesa library change {name} --from {}",
            text.display()
        )
    });
    let out = Outgoing {
        item: format!("skills/{name}"),
        look: format!("mesa library diff {name}"),
        main: own.main,
        mine: own.mine,
        sent: own.draft.sent,
        behind,
        name,
    };
    let mut draft = own.draft;
    send(call, &desk, &out, &parent, |number| {
        place.alone(|| {
            (draft.sent, draft.stands) = (Some(number), None);
            Drafts::of(&place, &desk.state).save(&draft)
        })?
    })
}

fn unwritten() -> Failure {
    Failure::internal("git could not write your change")
}

/// `own` sent as one commit after `parent`, the way this library approves; `keep` keeps the number it got.
pub fn send(
    call: &Call,
    desk: &Desk,
    own: &Outgoing,
    parent: &str,
    keep: impl FnOnce(u64) -> Result<(), Failure>,
) -> Said {
    if desk.state.way == Way::PullRequests {
        return pull_request(call, desk, own, parent, keep);
    }
    let me = desk.signer()?;
    if !me.may(Right::Propose) {
        return Err(Failure::usage(roles::refusal(Right::Propose)));
    }
    let name = &own.name;
    let message = words(call, own)?;
    checked(call, desk, own, &message)?;

    let main = desk.repo.sure_tree(parent).map_err(Failure::internal)?;
    let after = replaced(desk, own, &main)?;
    let approvers = approvers(desk, me, &check::differing(&main, &after))?;

    let tree = desk.repo.tree_of(&after).ok_or_else(unwritten)?;
    let start = &desk.state.start;
    let signed = Proposal::write(start, &me.id, &message, (&main, &after), |text, space| {
        desk.key.sign(text, space)
    })?;
    let commit = desk
        .repo
        .commit(&tree, Some(parent), &signed, &desk.me)
        .ok_or_else(unwritten)?;
    // As every Mac will read it.
    let read = Proposal::read(&desk.repo, start, parent, &commit);
    if !read.is_ok_and(|p| p.signed_by(me)) {
        return Err(unwritten());
    }
    let (number, url) = sent(desk, name, &commit, &message)?;
    let open = kept(call, desk, own, number, keep)?;
    let who = approvers.join(" or ");
    let text = format!("sent as proposal {number}. {who} can approve it.{open}");
    let data = json!({"name": name, "number": number, "url": url, "commit": commit, "approvers": approvers});
    Ok((data, text))
}

/// The same as a pull request, which the host's own rules approve: no key, touch or role.
fn pull_request(
    call: &Call,
    desk: &Desk,
    own: &Outgoing,
    parent: &str,
    keep: impl FnOnce(u64) -> Result<(), Failure>,
) -> Said {
    let name = &own.name;
    let message = words(call, own)?;
    checked(call, desk, own, &message)?;
    let main = desk.repo.sure_tree(parent).map_err(Failure::internal)?;
    let after = replaced(desk, own, &main)?;
    let made = desk.repo.tree_of(&after);
    let made = made.and_then(|tree| desk.repo.commit(&tree, Some(parent), &message, &desk.me));
    let commit = made.ok_or_else(unwritten)?;
    let (number, _) = sent(desk, name, &commit, &message)?;
    let open = kept(call, desk, own, number, keep)?;
    let url = desk.at.pull_page(number);
    let text = format!(
        "opened pull request {number}: {url}\nIt is approved and merged there, and then reaches every Mac by itself.{open}"
    );
    let data = json!({"name": name, "number": number, "url": url, "commit": commit});
    Ok((data, text))
}

/// The proposal `number` kept as what `own` was sent as, in place of an older one, which it stands for.
fn kept(
    call: &Call,
    desk: &Desk,
    own: &Outgoing,
    number: u64,
    keep: impl FnOnce(u64) -> Result<(), Failure>,
) -> Result<String, Failure> {
    keep(number)?;
    crate::library::audit::done(
        call,
        "library.proposed",
        &format!("proposal-{number}"),
        json!({"items": [own.item]}),
    );
    let open = own.sent.filter(|old| desk.at.close(*old).is_err());
    if let Some(old) = own.sent.filter(|_| open.is_none()) {
        cleared(desk, &own.name, old);
    }
    Ok(open.map_or(String::new(), |old| {
        format!(
            "\n! Your older proposal {old} is still open; close it at {}.",
            desk.at.host.name()
        )
    }))
}

/// The branch Mesa made for the proposal `old` of `name` gone, as Bitbucket keeps the one of a pull request
/// that was declined. One that is not Mesa's own, or that somebody pushed to, stays.
fn cleared(desk: &Desk, name: &str, old: u64) {
    let branch = desk.at.own_branch(old);
    let sent = branch
        .as_deref()
        .and_then(|b| b.strip_prefix(&*branch_of(name, "")));
    if let (Some(branch), Some(sent)) = (&branch, sent)
        && sent.len() == 8
    {
        desk.repo.unsend_only(&desk.state.url, branch, sent);
    }
}

/// The branch of a proposal of `name`, which ends with the start of its one commit's id.
fn branch_of(name: &str, commit: &str) -> String {
    format!("mesa/{name}-{}", commit.get(..8).unwrap_or(commit))
}

/// What the approver reads: one line, and why.
fn words(call: &Call, own: &Outgoing) -> Result<String, Failure> {
    let clean = |flag| {
        let text = call.values.value(flag).unwrap_or_default();
        crate::shared::text::untrusted::typeable(text)
            .trim()
            .to_owned()
    };
    let (why, title) = (clean("why"), clean("title"));
    let title = if title.is_empty() {
        let verb = if own.main.is_empty() { "Add" } else { "Change" };
        format!("{verb} {}", own.name)
    } else {
        title
    };
    if why.is_empty() || title.contains('\n') || title.chars().count() > 100 {
        return Err(Failure::usage(
            "say why with --why, and a title in one line of at most 100 characters",
        ));
    }
    Ok(format!("{title}\n\n{why}"))
}

/// Refuses what must not leave this Mac, or is not what its person read.
fn checked(call: &Call, desk: &Desk, own: &Outgoing, message: &str) -> Result<(), Failure> {
    let name = &own.name;
    let version = desk.repo.tree(&desk.state.version.commit);
    if of_item(&own.item, &version.map_err(Failure::internal)?) != own.main {
        let message = match desk.state.way {
            Way::Signed => format!(
                "a change to {name} was merged and waits for its approver's signature; send yours after that"
            ),
            Way::PullRequests => format!(
                "this Mac refused the newest version of the library, which has another {name}: see mesa library status, and mend it at {} first",
                desk.at.host.name()
            ),
        };
        return Err(Failure::usage(message));
    }
    if let Some(behind) = &own.behind {
        return Err(Failure::usage(behind.clone()));
    }
    let id = compare::id(&desk.repo, &own.main, &own.mine);
    if id.is_none() || id.as_deref() != call.values.value("seen") {
        let message = format!(
            "look at what would be sent with {}, and give the id it shows with --seen; nothing was sent",
            own.look
        );
        return Err(Failure::usage(message));
    }
    if check::differing(&own.main, &own.mine).is_empty() {
        let message = format!("the library's main branch has this text of {name} already");
        return Err(Failure::usage(message));
    }
    let key = |text: &str| crate::decisions::guardrail::patterns::secret(text);
    let files = desk.repo.files(&own.mine);
    let files = files.ok_or_else(|| Failure::internal("your copy does not read"))?;
    let mut kept = files.iter().filter_map(|f| {
        let text = String::from_utf8_lossy(&f.bytes);
        Some((f.path.as_str(), key(&text).or_else(|| key(&f.path))?))
    });
    let found = key(message).map(|what| ("what you say about it", what));
    if let Some((file, what)) = found.or_else(|| kept.next()) {
        let message = format!(
            "nothing was sent: {file} holds what looks like a key ({what}). Whoever can open the library could read it for good."
        );
        return Err(Failure::new("holds_a_key", message));
    }
    Ok(())
}

/// The main branch's files with the Skill, the bot or the note as `own` has it.
fn replaced(desk: &Desk, own: &Outgoing, main: &[Entry]) -> Result<Vec<Entry>, Failure> {
    let mut after: Vec<Entry> = main.to_vec();
    after.retain(|e| !own.main.contains(e));
    after.extend(own.mine.iter().cloned());
    let held = desk.repo.held(after.clone());
    if own.mine.iter().any(|e| !held.contains(e)) {
        return Err(Failure::usage(format!(
            "the library leaves {} out, so nobody would get this: take its name out of library.yaml at {} first",
            own.name,
            desk.at.host.name()
        )));
    }
    let files: Option<Vec<File>> = desk.repo.files(&held);
    let files = files.ok_or_else(|| Failure::internal("your change does not read"))?;
    match content::refusal(&files, &crate::skills::service::shipped()?) {
        Some(why) => Err(Failure::usage(format!("a library cannot hold this: {why}"))),
        None => Ok(after),
    }
}

/// Who may approve a change of `paths` by `me`; with nobody, who could be added.
fn approvers(desk: &Desk, me: &Person, paths: &[String]) -> Result<Vec<String>, Failure> {
    let everyone = desk.roster.now().iter();
    let fit = |p: &&Person| {
        check::independent(p, me).is_ok()
            && paths.iter().all(|path| check::allowed(p, path).is_ok())
    };
    let ready = everyone.clone().filter(fit).filter(|p| p.key.is_some());
    let ready: Vec<String> = ready.map(|p| p.login.clone()).collect();
    if !ready.is_empty() {
        return Ok(ready);
    }
    let soon = |p: &&Person| {
        let mut p = (*p).clone().confirmed();
        let waits = p.key.is_none() || !desk.roster.now().contains(&p);
        p.key = None;
        waits && fit(&&p)
    };
    let soon: Vec<&str> = everyone
        .clone()
        .filter(soon)
        .map(|p| p.login.as_str())
        .collect();
    let mut runs = everyone.filter(|p| p.may(Right::People));
    let ask = match runs.next() {
        Some(p) if p.id != me.id && p.role != Role::Owner => p.login.clone(),
        Some(p) if p.id != me.id => format!("{}, the owner,", p.login),
        _ => "someone else who may invite people, or do it yourself,".into(),
    };
    let ready = if soon.is_empty() {
        String::new()
    } else {
        let who = soon.join(" or ");
        format!(" {who} could, once their key is accepted and they are confirmed.")
    };
    let message = format!(
        "nothing was sent, as nobody may approve it yet: nobody approves their own change, or one by someone they added.{ready} Another approver can be added: ask {ask} to run mesa library invite <GitHub name> --role approver, or mesa library role <GitHub name> approver for someone who is in it already."
    );
    Err(Failure::new("no_approver", message))
}

/// The change on a branch of its own at the host, and asked to be merged: its number and address.
fn sent(desk: &Desk, name: &str, commit: &str, message: &str) -> Result<(u64, String), Failure> {
    let branch = branch_of(name, commit);
    let url = &desk.state.url;
    let unsent = |why: String| Failure::internal(format!("nothing was proposed: {why}"));
    let to = format!("refs/heads/{branch}");
    desk.repo.send(url, commit, &to).map_err(unsent)?;
    let (title, why) = message.split_once("\n\n").unwrap_or((message, ""));
    let body = match desk.state.way {
        Way::Signed => {
            format!("{why}\n\nApprove this in Mesa: an approval on GitHub alone reaches no Mac.")
        }
        Way::PullRequests => why.to_owned(),
    };
    desk.at.propose(&branch, title, &body).map_err(|refusal| {
        desk.repo.unsend(url, &branch);
        unsent(failed(refusal).message)
    })
}
