//! What a Company library adds to the Audit log (docs/audit-log.md): ids, names and codes, and no word that
//! someone wrote.

use serde_json::{Value, json};

use crate::audit::event::{Event, note};
use crate::cli::dispatch::Call;
use crate::library::people::Person;
use crate::library::people::roles::Role;
use crate::library::place::{MERGED, Refused, State};
use crate::library::repo::APPROVED;
use crate::library::way::Way;

pub fn done(call: &Call, action: &'static str, target: &str, data: Value) {
    let target = Some(target);
    note(
        call,
        Event {
            action,
            target,
            data,
            ..Event::default()
        },
    );
}

/// `parts` of a bot from the library's `item`, by itself or by the person's yes. A part's name can be a rule's, which
/// someone wrote, so only its kind is kept.
pub fn bot(call: &Call, action: &'static str, item: &str, parts: &[String], by: &str) {
    let kind = |part: &String| part.split(':').next().unwrap_or_default().to_owned();
    let kinds: Vec<String> = parts.iter().map(kind).collect();
    let data = json!({"by": by, "parts": kinds});
    done(call, action, &crate::library::bots::shelf::path(item), data);
}

/// The version this Mac uses now, when a look brought one, and each mark refused since the last look.
pub fn looked(call: &Call, state: &State, brought: bool, before: &[Refused]) {
    if brought {
        let kind = match state.way {
            Way::Signed => APPROVED,
            Way::PullRequests => MERGED,
        };
        let data = json!({"commit": state.version.commit});
        done(
            call,
            "library.version_used",
            &format!("{kind}{}", state.version.number),
            data,
        );
    }
    let known = |r: &Refused| {
        before
            .iter()
            .any(|b| (&b.kind, b.number) == (&r.kind, r.number))
    };
    for refused in state.refused.iter().filter(|r| !known(r)) {
        let target = refused.mark();
        note(
            call,
            Event {
                action: "library.version_refused",
                target: Some(&target),
                result: "refused",
                ..Event::default()
            },
        );
    }
}

/// What this person made of the library's people.
pub fn roles(call: &Call, before: &[Person], after: &[Person]) {
    let role = |p: &Person| {
        let parts: Vec<&str> = p.parts.iter().map(|part| part.word()).collect();
        json!({"id": p.id, "role": p.role.word(), "parts": parts})
    };
    for is in after {
        let was = before.iter().find(|p| p.id == is.id);
        let changed = was.is_none_or(|was| (was.role, &was.parts) != (is.role, &is.parts));
        if is.role == Role::Owner && changed {
            done(call, "library.owner_changed", &is.login, role(is));
        } else if changed {
            done(call, "library.role_given", &is.login, role(is));
        }
        let Some(was) = was else { continue };
        if was.key != is.key {
            let code = is.key.as_ref().map(|k| k.code());
            done(
                call,
                "library.key_accepted",
                &is.login,
                json!({"id": is.id, "code": code}),
            );
        } else if !was.unconfirmed.is_empty() && is.unconfirmed.is_empty() {
            done(call, "library.role_confirmed", &is.login, role(is));
        }
    }
    for was in before.iter().filter(|p| after.iter().all(|q| q.id != p.id)) {
        done(call, "library.role_taken", &was.login, role(was));
    }
}
