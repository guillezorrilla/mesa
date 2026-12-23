//! What a look at the Company library brought, told in the Inbox: new versions to everyone, and each
//! change of roles to the owner and the admins, as one admin can make another alone.

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::library::bots::improve::{Change, Kind};
use crate::library::host::Host;
use crate::library::host::merges::{Stands, approval};
use crate::library::people::role_marks::RoleChange;
use crate::library::people::roles::Right;
use crate::library::place::State;
use crate::library::versions::check::Good;
use crate::library::way::Way;

/// One notice for all of `good`, in the proposers' words.
pub fn versions(call: &Call, state: &State, good: &[Good]) {
    let Some(newest) = good.last() else { return };
    let line = |g: &Good| {
        let title = g.title.trim_end_matches('.');
        if state.way == Way::PullRequests {
            // On a line before the repository's own words, which may claim anything.
            let url = g.url.iter().map(|url| format!(", {url}"));
            let by = approval(Host::of(&state.url), g.approver.as_deref());
            return format!(
                "Mesa: {by}{}\n\"{title}\", from {}",
                url.collect::<String>(),
                g.author
            );
        }
        let by = g.approver.as_deref().unwrap_or_default();
        if g.author.is_empty() {
            return format!("{title}. Taken back by {by}.");
        }
        format!("{title}. From {}, approved by {by}.", g.author)
    };
    let title = format!("New in {}: {}", state.name, newest.title);
    let detail: Vec<String> = good.iter().rev().map(line).collect();
    // By its number: a version that takes something back has the commit of the one before.
    let id = format!("{}:{}", state.start, newest.number);
    tell(call, &id, &title, &detail.join("\n"));
}

/// The company's Managed config put this profile in the library of `about`, as joining answered.
pub fn placed(call: &Call, start: &str, about: &Value) {
    let text = |key: &str| about[key].as_str().unwrap_or_default();
    let title = match about["instead"].as_str() {
        Some(old) => format!(
            "Your company moved you from {old}'s library to {}'s",
            text("name")
        ),
        None => format!("Your company put you in {}'s library", text("name")),
    };
    let skills = about["skills"].as_array().into_iter().flatten();
    let skills: Vec<&str> = skills.filter_map(Value::as_str).collect();
    let detail = format!(
        "Its skills are on: {}.\n{}",
        skills.join(", "),
        text("means")
    );
    tell(
        call,
        &format!("placed:{}:{start}", text("url")),
        &title,
        &detail,
    );
}

/// What the host shows as merged and this Mac does not use, once for each newest commit `main`.
pub fn refused(call: &Call, state: &State, main: Option<String>) {
    let merge = state.refused.iter().find(|r| r.kind == "merge");
    let (Some(refused), Some(main)) = (merge, main) else {
        return;
    };
    let title = format!("This Mac refused the newest version of {}", state.name);
    let detail = format!(
        "{}.\n{} shows it as merged. This Mac keeps version {} until it is mended there.",
        refused.why.trim_end_matches('.'),
        Host::of(&state.url).name(),
        state.version.number
    );
    tell(
        call,
        &format!("refused:{}:{main}", state.start),
        &title,
        &detail,
    );
}

/// How this person's pull request for `name` stands now, when that asks something of them.
pub fn stands(call: &Call, (name, page): (&str, &str), stands: Stands) {
    if !matches!(stands, Stands::Changes | Stands::Closed) {
        return;
    }
    let title = format!("Your change to {name} {}", stands.words());
    let id = crate::shared::state::uuid().unwrap_or_default();
    tell(
        call,
        &format!("pull:{id}"),
        &title,
        &format!("Read why at {page}"),
    );
}

/// A notice for each change in `changes`, unless this Mac's person is known to be neither the owner
/// nor an admin.
pub fn roles(call: &Call, state: &State, changes: &[RoleChange]) {
    let Some(newest) = changes.last() else { return };
    let host = crate::library::host::place(&state.url).map(|p| p.host);
    let me = host.ok().and_then(|h| h.me().ok());
    let me = me.and_then(|me| newest.people.iter().find(|p| p.id == me.id));
    if me.is_some_and(|p| !p.may(Right::People)) {
        return;
    }
    for change in changes {
        let title = format!("Roles in {}: {}", state.name, change.told.join(", "));
        let id = format!("{}:roles-{}", state.start, change.number);
        let detail = "If you did not expect this, ask them now. The owner can undo it.";
        tell(call, &id, &title, detail);
    }
}

/// The Skills in `names` changed in the library, so this Mac uses its person's copy no longer.
pub fn paused(call: &Call, state: &State, names: &[String]) {
    for name in names {
        let title = format!(
            "{} changed {name}, and this Mac uses that again",
            state.name
        );
        let detail = format!(
            "Your own copy is kept, and out of use. Compare them with: mesa library diff {name}"
        );
        let id = format!("{}:{}:{name}", state.start, state.version.number);
        tell(call, &format!("paused:{id}"), &title, &detail);
    }
}

/// `author` waits for this person's yes to `title`, their words.
pub fn asked(call: &Call, state: &State, head: &str, (author, title, number): (&str, &str, u64)) {
    let line = format!("{author} asks you to approve a change");
    let detail = format!("{title}\nLook at it with: mesa library proposal {number}");
    tell(
        call,
        &format!("asked:{}:{head}", state.start),
        &line,
        &detail,
    );
}

/// This person's change to `name` came back from `by`, with their sentence.
pub fn sent_back(
    call: &Call,
    state: &State,
    (name, number): (&str, u64),
    said: Option<(String, String)>,
) {
    let clean = crate::shared::text::untrusted::clean;
    let (title, detail) = match said {
        Some((by, why)) => (
            format!("{} sent your change to {name} back", clean(&by)),
            clean(&why),
        ),
        None => (
            format!(
                "Your change to {name} was closed at {}",
                Host::of(&state.url).name()
            ),
            "Nobody said why.".into(),
        ),
    };
    let id = format!("back:{}:{number}", state.start);
    tell(call, &id, &title, &detail);
}

/// A change that a session wrote and nobody has read yet.
pub fn drafted(call: &Call, name: &str) {
    let title = format!("A session wrote a change to {name} for you to read");
    let id = crate::shared::state::uuid().unwrap_or_default();
    let detail = format!(
        "It is not in use, and nothing is sent until you send it. Read it with: mesa library diff {name}"
    );
    tell(call, &format!("draft:{id}"), &title, &detail);
}

/// The company's text of the bot `name` changed: what came in by itself, what is the person's, and what waits
/// for them. Once for each text of it, named by `blob`.
pub fn bot_improved(
    call: &Call,
    state: &State,
    (name, blob): (&str, &str),
    itself: &[String],
    all: &[Change],
) {
    let line = |label: &str, titles: Vec<String>| {
        (!titles.is_empty()).then(|| format!("{label}: {}.", titles.join(", ")))
    };
    let of = |kind: Kind| {
        all.iter()
            .filter(|c| c.kind == kind)
            .map(Change::title)
            .collect()
    };
    let waits = line("Needs your yes", of(Kind::Waits));
    let lines = [
        waits,
        line("Changed by itself", itself.to_vec()),
        line(
            "Yours, kept, and the library has a newer one",
            of(Kind::Kept),
        ),
        Some(format!("Look at it with: mesa library improvements {name}")),
    ];
    let detail: Vec<String> = lines.into_iter().flatten().collect();
    let title = format!("{} improved {name}", state.name);
    let id = format!("bot:{}:{name}:{blob}", state.start);
    tell(call, &id, &title, &detail.join("\n"));
}

/// The company took `item`, from which the bot `name` came, out of its library.
pub fn bot_gone(call: &Call, state: &State, (name, item): (&str, &str)) {
    let title = format!("{} took {item} out of its library", state.name);
    let detail =
        format!("Your bot {name} stays as it is, and is yours. It gets no more improvements.");
    let id = format!("bot-gone:{}:{}:{name}", state.start, state.version.commit);
    tell(call, &id, &title, &detail);
}

fn tell(call: &Call, id: &str, title: &str, detail: &str) {
    // What it tells is in force whether or not the Inbox takes the notice.
    let _ = crate::notifications::inbox::library_notice(
        call,
        &format!("library:{id}"),
        &crate::notifications::inbox::title(title),
        detail,
    );
}
