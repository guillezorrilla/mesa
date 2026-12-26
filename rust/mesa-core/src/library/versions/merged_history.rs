//! The history of a Company library whose changes are merged at the host: the commits of its main branch,
//! each with what the host says of its pull request.

use serde_json::json;

use crate::cli::output::Failure;
use crate::library::host;
use crate::library::host::merges::approval;
use crate::library::people::staff::Said;
use crate::library::place::State;
use crate::library::proposals::compare;
use crate::library::proposals::draft::of_skill;
use crate::library::repo::log::Commit;
use crate::library::repo::{Entry, Repo};
use crate::library::versions::check::short;
use crate::library::versions::merged::{of, versions};

/// The versions that changed the Skill `name`, or any, or with `at` what that one did.
pub fn history(repo: &Repo, state: &State, name: Option<&str>, at: Option<u32>) -> Said {
    let unread = || Failure::internal("the library's history does not read");
    let tip = &state.version.commit;
    let all = versions(repo, &state.start, tip).ok_or_else(unread)?;
    let tree = |commit: &Commit| -> Result<Vec<Entry>, Failure> {
        let all = repo.held(repo.sure_tree(&commit.id).map_err(Failure::internal)?);
        Ok(name.map_or(all.clone(), |name| of_skill(name, &all)))
    };
    let own = name.map(|name| format!("skills/{name}"));
    let paths = own
        .as_deref()
        .map_or(vec!["skills", "bots", "vault"], |own| vec![own]);
    let changed = repo.changed(&state.start, tip, &paths).ok_or_else(unread)?;
    let first = !tree(&all[0].1)?.is_empty();
    let is = |(n, c): &&(u32, Commit)| (*n == 1 && first) || changed.iter().any(|x| x.id == c.id);
    let rows: Vec<&(u32, Commit)> = all.iter().filter(is).collect();
    if let Some(name) = name.filter(|_| rows.is_empty()) {
        let message = format!("{} never had a skill {name}", state.name);
        return Err(Failure::new("not_found", message));
    }
    if let Some(number) = at {
        let found = rows.iter().find(|(n, _)| *n == number);
        let (_, commit) = found.ok_or_else(|| {
            Failure::new("not_found", format!("version {number} did not change that"))
        })?;
        let before = all.iter().find(|(n, _)| n + 1 == number);
        let before = before.map_or(Ok(Vec::new()), |(_, c)| tree(c))?;
        let files = compare::shown(repo, &before, &tree(commit)?).map_err(Failure::internal)?;
        let text = compare::words(&files);
        return Ok((json!({"version": number, "files": files}), text));
    }
    // Without the host's answer the commits speak for themselves.
    let merges = host::place(&state.url).ok().and_then(|at| at.merges().ok());
    let merges = merges.unwrap_or_default();
    let mut data = Vec::new();
    let mut lines = Vec::new();
    for (number, commit) in rows.into_iter().rev() {
        let merge = of(&merges.read, commit);
        let title = merge.map_or(short(&commit.subject), |m| short(&m.title));
        let author = merge.map_or(short(&commit.name), |m| m.author.clone());
        let approver = merge
            .map(|m| m.approvers.join(" and "))
            .filter(|by| !by.is_empty());
        let url = merge.map(|m| m.url.as_str());
        let by = approval(*number, approver.as_deref());
        lines.push(format!(
            "{number}  {title}, from {author}; {by}{}",
            url.map_or(String::new(), |url| format!("  {url}"))
        ));
        let gone = *number > 1 && name.is_some() && tree(commit)?.is_empty();
        data.push(json!({
            "version": number, "title": title, "author": author, "approver": approver, "url": url,
            "at": crate::shared::state::iso(commit.at.saturating_mul(1000)), "gone": gone,
        }));
    }
    let mut result = json!({"versions": data});
    if let Some(why) = merges.missing {
        result["missing"] = json!(why);
        lines.push(why);
    }
    Ok((result, lines.join("\n")))
}
