//! Which projects an advisor advises by itself (its `advises`): its own project (`this`), the
//! ones it names, or every one (`all`). It is the fallback after a session's own advisor and its
//! project's (mesa.yaml `advisor.name`), which win.

use serde_json::{Value, json};

use crate::bots::advisor::link::is_advisor;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// A review advisor's PR rule follows its assignments, independent of its chat project.
/// This scope cannot be a project slug.
pub(crate) const PROJECTS: &str = "advised projects";

pub(crate) fn review_rule(rule: &Value) -> bool {
    rule["project"] == PROJECTS
        && rule["run"] == "ask"
        && rule["when"] == "pr"
        && rule["pr"] == "checks-passed"
}

/// The exact definition that may run for this project. Keep the saved rule intact.
fn for_project(review: &Value, project: &str) -> Value {
    let mut rule = review.clone();
    rule["project"] = json!(project);
    rule["prompt"] = json!(
        review["prompt"]
            .as_str()
            .unwrap_or_default()
            .replace("<project>", project)
    );
    rule
}

pub(crate) fn matches_review(saved: &Value, ran: &Value) -> bool {
    review_rule(saved)
        && ran["name"] == saved["name"]
        && ran["project"]
            .as_str()
            .is_some_and(|project| for_project(saved, project) == *ran)
}

/// Resolve before the tick reads forges and reconciles queued work, so a removed assignment
/// cancels its runs and each repository keeps its own event history.
pub(crate) fn reviews(
    call: &Call,
    rules: &mut Vec<Value>,
    bots: &[Value],
) -> Result<Vec<Value>, Failure> {
    let reviews: Vec<_> = rules
        .iter()
        .filter(|rule| {
            review_rule(rule)
                && rule["enabled"] == true
                && bots
                    .iter()
                    .any(|b| b["name"] == rule["bot"] && b.get("advisorLines").is_some())
        })
        .cloned()
        .collect();
    rules.retain(|r| !review_rule(r));
    let mut held = Vec::new();
    if reviews.is_empty() {
        return Ok(held);
    }
    let file = crate::profile::context::path_of(call, "registry");
    for entry in crate::projects::registry::registry_read(std::path::Path::new(&file))? {
        let Some(project) = entry["name"].as_str() else {
            continue;
        };
        let Ok(settings) =
            crate::projects::registry::project_full(entry["path"].as_str().unwrap_or_default())
        else {
            // Do not cancel or dispatch a pending review while its assignment is unreadable.
            held.extend(reviews.iter().map(|r| for_project(r, project)));
            continue;
        };
        let advisor = &settings["advisor"];
        let assigned = match advisor["name"].as_str() {
            Some(name) => {
                if !super::link::checks_of(&advisor["checks"])
                    .iter()
                    .any(|check| check == "pull-request")
                {
                    continue;
                }
                Some(name)
            }
            None => of_project(bots, project).and_then(|bot| bot["name"].as_str()),
        };
        let Some(name) = assigned else { continue };
        for review in reviews.iter().filter(|r| {
            r["bot"]
                .as_str()
                .is_some_and(|n| n.eq_ignore_ascii_case(name.trim()))
        }) {
            rules.push(for_project(review, project));
        }
    }
    Ok(held)
}

/// `advises` as `mesa bots set <name> advises` takes it: this, all, or projects comma-separated.
pub(crate) fn parsed(text: &str) -> Value {
    let named = text.split(',').map(str::trim).filter(|p| !p.is_empty());
    let mut projects: Vec<&str> = Vec::new();
    for project in named {
        if !projects.contains(&project) {
            projects.push(project);
        }
    }
    json!(projects)
}

/// What `advises` of `bot` names.
fn named(bot: &Value) -> Vec<&str> {
    let named = bot["advises"].as_array().into_iter().flatten();
    named.filter_map(Value::as_str).collect()
}

/// Refused when `bot` advises and is no advisor, says `this` with no project, mixes `this` or
/// `all` with names, or names a project that is not registered.
pub(crate) fn checked(call: &Call, bot: &Value) -> Result<(), Failure> {
    let named = named(bot);
    if named.is_empty() {
        return Ok(());
    }
    let name = bot["name"].as_str().unwrap_or_default();
    if !is_advisor(bot) {
        let message =
            format!("{name} is no advisor, so it advises nothing: give it advisorLines first");
        return Err(Failure::usage(message));
    }
    let word = named.iter().find(|p| ["this", "all"].contains(p));
    match (word, named.len()) {
        (Some(word), 1) => {
            if *word == "this" && bot.get("project").is_none() {
                let message = format!(
                    "{name} has no project, so it cannot advise this one: give it a project, or name the projects"
                );
                return Err(Failure::usage(message));
            }
            Ok(())
        }
        (Some(_), _) => Err(Failure::usage(
            "advises is this, all, or projects comma-separated",
        )),
        (None, _) => named
            .iter()
            .try_for_each(|p| crate::projects::registry::registered_failure(call, p)),
    }
}

/// Whether `bot`'s `advises` names `project` itself: as its own, or by name.
fn names(bot: &Value, project: &str) -> bool {
    named(bot)
        .iter()
        .any(|p| *p == project || (*p == "this" && bot["project"] == project))
}

/// The advisor of `bots` that advises `project` by itself: the first that names it, else the first
/// that advises every project.
pub(crate) fn of_project<'a>(bots: &'a [Value], project: &str) -> Option<&'a Value> {
    let advisors = || bots.iter().filter(|bot| is_advisor(bot));
    advisors()
        .find(|bot| names(bot, project))
        .or_else(|| advisors().find(|bot| named(bot) == ["all"]))
}

/// The advisor `project` has already, by name: its own (mesa.yaml `advisor.name`), else one that
/// advises it by itself; none when it has none.
pub(crate) fn already(
    call: &Call,
    config: &Value,
    project: &str,
) -> Result<Option<String>, Failure> {
    let file = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry_read(std::path::Path::new(&file))?;
    let rows = crate::projects::registry::rows_read(&registry, config)?;
    let row = rows.iter().find(|row| row["name"] == project);
    let own = row.and_then(|row| row["overrides"]["advisor"]["name"].as_str());
    if let Some(own) = own {
        return Ok(Some(own.to_owned()));
    }
    let bots = crate::bots::store::list(call)?;
    Ok(of_project(&bots, project).and_then(|bot| bot["name"].as_str().map(str::to_owned)))
}

/// The projects of `projects` that `bot` is the advisor of by its `advises`.
pub(crate) fn advising<'a>(bots: &[Value], bot: &Value, projects: &[&'a str]) -> Vec<&'a str> {
    let wins = |p: &&str| of_project(bots, p).is_some_and(|b| b["id"] == bot["id"]);
    projects.iter().copied().filter(wins).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn advisor(id: &str, project: Option<&str>, advises: &[&str]) -> Value {
        let mut bot = json!({"id": id, "name": id, "advisorLines": 400, "advises": advises});
        if let Some(project) = project {
            bot["project"] = json!(project);
        }
        bot
    }

    #[test]
    fn a_project_is_advised_by_the_one_that_names_it_before_one_that_advises_all() {
        let bots = [
            json!({"id": "w", "name": "w", "project": "tide", "advises": ["this"]}),
            advisor("all", None, &["all"]),
            advisor("own", Some("tide"), &["this"]),
            advisor("named", Some("tide"), &["harbour", "tide"]),
        ];
        assert_eq!(of_project(&bots, "tide").unwrap()["id"], "own");
        assert_eq!(of_project(&bots, "harbour").unwrap()["id"], "named");
        assert_eq!(of_project(&bots, "reef").unwrap()["id"], "all");
        assert!(of_project(&bots[..1], "tide").is_none());
        let projects = ["tide", "harbour", "reef"];
        assert_eq!(advising(&bots, &bots[1], &projects), ["reef"]);
        assert_eq!(parsed(" tide, harbour,tide,"), json!(["tide", "harbour"]));
    }
}
