//! `mesa library take-back`: a Skill as an earlier approved version had it, by one person who may approve it,
//! as nobody new could have written that text. Who may not asks for it by proposing the older text.

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::compare;
use crate::library::desk::Desk;
use crate::library::draft_command::{of_skill, skill};
use crate::library::repo::APPROVED;
use crate::library::roles::{self, Part, Right};
use crate::library::staff::Said;

/// The version number in the flag `flag`.
pub fn version(call: &Call, flag: &str) -> Result<Option<u32>, Failure> {
    let read = |n: &str| {
        n.parse().map_err(|_| {
            Failure::usage(format!(
                "--{flag} is a version's number, as mesa library history shows"
            ))
        })
    };
    call.values.value(flag).map(read).transpose()
}

pub fn take_back(call: &Call) -> Said {
    let name = skill(call)?;
    let to = version(call, "to")?.unwrap_or_default();
    let desk = Desk::open(call)?;
    let right = Right::Approve(Part::Skills);
    let me = desk.mine().filter(|p| p.may(right)).ok_or_else(|| {
        let message = format!(
            "{}. Ask for it: mesa library change {name} --at {to}, and propose that",
            roles::refusal(right)
        );
        Failure::usage(message)
    })?;
    let at = desk.standing()?;
    let message = format!("take back skills/{name}\nto {to}\n");
    let checks = desk.checks(&at.shipped);
    let (_, ledger) = checks
        .judged(at.last(), &at.ledger, at.next, (&at.commit, &message), me)
        .map_err(|why| Failure::usage(format!("{name} cannot go back to version {to}: {why}")))?;
    let of = |ledger: &crate::library::ledger::Ledger| {
        let files = ledger.files(&desk.repo, &at.commit);
        files
            .map(|files| of_skill(name, &files))
            .map_err(Failure::internal)
    };
    let (before, after) = (of(&at.ledger)?, of(&ledger)?);
    let id = compare::id(&desk.repo, &before, &after);
    let id = id.ok_or_else(|| Failure::internal("the two texts could not be compared"))?;
    if call.values.value("seen") != Some(&id) {
        let files = compare::shown(&desk.repo, &before, &after).map_err(Failure::internal)?;
        let text = format!(
            "{}\n\nNothing was changed. To do exactly this: mesa library take-back {name} --to {to} --seen {id}",
            compare::words(&files)
        );
        return Ok((json!({"done": false, "files": files, "id": id}), text));
    }
    desk.signer()?;
    let mark = format!("{APPROVED}{}", at.next);
    desk.mark(&mark, &at.commit, &message)?;
    crate::library::take::taken(call, at.next)?;
    let data = json!({"item": format!("skills/{name}"), "to": to});
    crate::library::audit::done(call, "library.version_taken_back", &mark, data);
    let text = format!(
        "{name} is as it was in version {to}. That is version {}, and every Mac takes it by itself.",
        at.next
    );
    Ok((json!({"done": true, "version": at.next}), text))
}
