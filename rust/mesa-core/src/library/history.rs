//! `mesa library history`: every version of the library or of one Skill, who wrote and who approved it, and
//! each change of roles, all read from the signed marks.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::check::Good;
use crate::library::compare;
use crate::library::content::File;
use crate::library::desk::Desk;
use crate::library::draft_command::skill;
use crate::library::folder::same;
use crate::library::merged_history;
use crate::library::place::Place;
use crate::library::staff::Said;
use crate::library::take_back::version;
use crate::library::way::Way;

/// The files of `good` in the Skill `name`, or all of them.
fn of(good: &Good, name: Option<&str>) -> Vec<File> {
    let mut files = good.files.clone();
    if let Some(name) = name {
        files.retain(|f| f.path.starts_with(&format!("skills/{name}/")));
    }
    files
}

pub fn history(call: &Call) -> Said {
    let name = match call.arg("skill") {
        "" => None,
        _ => Some(skill(call)?),
    };
    let place = Place::here(call);
    let state = place.require()?;
    if state.way == Way::PullRequests {
        let repo = crate::library::take::copy(&place)?;
        return merged_history::history(&repo, &state, name, version(call, "at")?);
    }
    let desk = Desk::open(call)?;
    let versions = desk.standing()?.versions;
    let none = Vec::new();
    let texts: Vec<Vec<File>> = versions.iter().map(|good| of(good, name)).collect();
    let before = |i: usize| if i == 0 { &none } else { &texts[i - 1] };
    let changed: Vec<usize> = (0..versions.len())
        .filter(|i| !same(before(*i), &texts[*i]))
        .collect();
    if let Some(name) = name.filter(|_| changed.is_empty()) {
        let message = format!("{} never had a Skill {name}", desk.state.name);
        return Err(Failure::new("not_found", message));
    }
    if let Some(number) = version(call, "at")? {
        let at = changed.into_iter().find(|i| versions[*i].number == number);
        let at = at.ok_or_else(|| {
            Failure::new("not_found", format!("version {number} did not change that"))
        })?;
        return shown(&desk, &versions[at], before(at), &texts[at]);
    }
    let row = |i: &usize| {
        let good = &versions[*i];
        json!({
            "version": good.number, "title": good.title, "author": good.author,
            "approver": good.approver,
            "at": good.at.map(|at| crate::shared::state::iso(at.saturating_mul(1000))),
            "gone": texts[*i].is_empty(),
        })
    };
    let rows: Vec<Value> = changed.iter().rev().map(row).collect();
    let mut lines: Vec<String> = changed.iter().rev().map(|i| line(&versions[*i])).collect();
    let mut data = json!({"versions": rows});
    if name.is_none() {
        let roles = desk.roster.changes.iter().rev();
        let roles: Vec<Value> = roles
            .map(|c| json!({"number": c.number, "told": c.told}))
            .collect();
        lines.extend(
            desk.roster
                .changes
                .iter()
                .rev()
                .map(|c| format!("roles {}  {}", c.number, c.told.join(", "))),
        );
        data["roles"] = json!(roles);
    }
    Ok((data, lines.join("\n")))
}

fn line(good: &Good) -> String {
    let by = match (&*good.author, &good.approver) {
        ("", Some(by)) => format!(", taken back by {by}"),
        (from, Some(by)) => format!(", from {from}, approved by {by}"),
        (from, None) => format!(", from {from}"),
    };
    format!("{}  {}{by}", good.number, good.title)
}

/// What one version did.
fn shown(desk: &Desk, good: &Good, before: &[File], after: &[File]) -> Said {
    let unread = || Failure::internal("the version could not be compared");
    let entries = |files: &[File]| desk.repo.entries(files).ok_or_else(unread);
    let files = compare::shown(&desk.repo, &entries(before)?, &entries(after)?);
    let files = files.map_err(Failure::internal)?;
    let text = format!("{}\n\n{}", line(good), compare::words(&files));
    Ok((json!({"version": good.number, "files": files}), text))
}
