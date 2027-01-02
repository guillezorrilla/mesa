//! What a team would be: each role's bot worked out whole, before anything is written.

use std::path::Path;

use serde_json::{Value, json};

use crate::agents::permission_modes::DEFAULT_BOT_MODE;
use crate::bots::crew::Crew;
use crate::bots::record::avatar;
use crate::bots::record::create::{self, New};
use crate::bots::templates::{catalog, make};
use crate::bots::{cost::Costs, groups, note, store, usage};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::record::store::GENERAL_PROJECT;

const LEAD: &str = "lead";

/// One bot of a team, not made yet.
pub(super) struct Member {
    pub role: String,
    pub name: String,
    /// Why it cannot be made, else.
    pub plan: Result<make::Plan, Failure>,
    /// What the person sees of it before they press Create.
    pub row: Value,
}

pub(super) struct Team {
    pub name: String,
    pub rules: String,
    pub members: Vec<Member>,
    /// What the whole team may spend in a week, when it is not split.
    pub shared: Option<f64>,
}

fn shipped() -> Result<Value, Failure> {
    let text = include_str!("../../../templates/teams.yaml");
    crate::shared::formats::yaml::read(Path::new("teams.yaml"), text)
}

/// The roles of `kind` but those the person left out; the lead stays, and one more.
fn roles(call: &Call, all: &Value) -> Result<Vec<String>, Failure> {
    let kind = call.values.value("kind").unwrap_or("dev");
    let mut teams = all["teams"].as_array().into_iter().flatten();
    let team = teams.find(|team| team["id"] == kind);
    let team = team.ok_or_else(|| Failure::usage(format!("--kind is dev or small, not {kind}")))?;
    let of = team["roles"].as_array().into_iter().flatten();
    let mut roles: Vec<String> = of.filter_map(|r| r.as_str().map(str::to_owned)).collect();
    let without = call.values.value("without").unwrap_or_default();
    for out in crate::tasks::create::comma_list(without) {
        if out == LEAD {
            return Err(Failure::usage("a team keeps its lead, who leads the group"));
        }
        let at = roles.iter().position(|role| *role == out);
        let at = at.ok_or_else(|| Failure::usage(format!("{kind} has no {out}")))?;
        roles.remove(at);
    }
    match roles.len() {
        0 | 1 => Err(Failure::usage("a team has at least 2 bots")),
        _ => Ok(roles),
    }
}

/// What `--flag role=value,...` says of `roles`.
fn pairs(call: &Call, flag: &str, roles: &[String]) -> Result<Vec<(String, String)>, Failure> {
    let given = call.values.value(flag).unwrap_or_default();
    let pair = |pair: String| {
        let (role, value) = pair
            .split_once('=')
            .filter(|(role, _)| roles.iter().any(|r| r == role))
            .ok_or_else(|| {
                Failure::usage(format!(
                    "--{flag} is role=value of the team's own roles ({}), not {pair}",
                    roles.join(", ")
                ))
            })?;
        Ok((role.to_owned(), value.trim().to_owned()))
    };
    let all = crate::tasks::create::comma_list(given);
    all.into_iter().map(|each| pair(each.to_string())).collect()
}

/// The agent the bot of `role` runs on, and its model when one was picked: the person's choice, as
/// `codex` or `codex:<model>`, else the default agent of `project` or of Mesa.
fn runs(
    call: &Call,
    config: &Value,
    project: &str,
    role: &str,
    chosen: &[(String, String)],
) -> Result<(String, Option<String>), Failure> {
    let Some((_, picked)) = chosen.iter().find(|(r, _)| r == role) else {
        return Ok((create::default_agent(call, config, Some(project))?, None));
    };
    let (agent, model) = picked.split_once(':').unwrap_or((picked, ""));
    Ok((
        agent.to_owned(),
        (!model.is_empty()).then(|| model.to_owned()),
    ))
}

/// The name of each of `roles`: the person's, else the role's, with a number when a bot or the memory of
/// one that was removed has it.
fn names(
    call: &Call,
    config: &Value,
    roles: &[String],
    bots: &[Value],
) -> Result<Vec<String>, Failure> {
    let chosen = pairs(call, "names", roles)?;
    let mut names: Vec<String> = Vec::new();
    for role in roles {
        let own = chosen.iter().find(|(r, _)| r == role);
        let name = match own {
            Some((_, name)) => name.clone(),
            None => {
                let free = |name: &String| {
                    store::position(bots, name).is_none()
                        && !note::exists(config, name)
                        && !names.contains(name)
                        && !chosen
                            .iter()
                            .any(|(_, other)| other.eq_ignore_ascii_case(name))
                };
                let numbered = (2..).map(|n| format!("{role}-{n}"));
                let mut all = std::iter::once(role.clone()).chain(numbered);
                all.find(free).unwrap_or_default()
            }
        };
        if names.iter().any(|other| other.eq_ignore_ascii_case(&name)) {
            return Err(Failure::usage(format!("two bots cannot both be {name}")));
        }
        names.push(name);
    }
    Ok(names)
}

/// What the person lets the team spend in a week; none for no limit.
fn budget(call: &Call) -> Result<Option<f64>, Failure> {
    let text = call.flag("budget");
    let usd = text.parse::<f64>().ok();
    let usd = usd.filter(|usd| usd.is_finite() && *usd >= 0.0);
    let usd = usd.ok_or_else(|| {
        Failure::usage(format!(
            "--budget is dollars a week such as 50, 0 for no limit, not {text}"
        ))
    })?;
    Ok((usd > 0.0).then_some(usd))
}

/// The template the bot of `role` is made from: a shipped one, with what the team asks of it, or one of
/// the role's own, with no rules. `general`: what it needs of its one project nobody can say, as each
/// item names its own.
fn template(call: &Call, name: &str, role: &Value, general: bool) -> Result<Value, Failure> {
    let purpose = role["purpose"].as_str().unwrap_or_default();
    let Some(id) = role["template"].as_str() else {
        return Ok(
            json!({"id": name, "name": name, "purpose": purpose, "goals": [], "rules": [],
            "permissionMode": DEFAULT_BOT_MODE,
            "needs": []}),
        );
    };
    let mut template = catalog::get(call, id)?;
    let own = template["purpose"].as_str().unwrap_or_default();
    template["purpose"] = json!(format!("{own}\n\n{purpose}"));
    if general {
        template["needs"] = json!([]);
        // Its rules watch the pull requests of one project; here the work comes by handover alone.
        template["rules"] = json!([]);
    }
    Ok(template)
}

/// The team the words of `call` ask for; one of its bots that cannot be made says why.
pub(super) fn team(call: &Call, config: &Value) -> Result<Team, Failure> {
    let all = shipped()?;
    let name = groups::store::free_name(call, call.arg("name"))?;
    // General is no project: its workers start in the one an item names.
    let project = call.values.value("project").unwrap_or_default();
    let project = if project == GENERAL_PROJECT {
        ""
    } else {
        project
    };
    if !project.is_empty() {
        crate::projects::registry::registered_failure(call, project)?;
    }
    let bots = store::list(call)?;
    let roles = roles(call, &all)?;
    let names = names(call, config, &roles, &bots)?;
    let agents = pairs(call, "agents", &roles)?;
    let budget = budget(call)?;
    let shared = budget.filter(|_| call.values.given("shared"));
    // To the cent, and never more than the whole.
    let each = budget
        .filter(|_| shared.is_none())
        .map(|usd| (usd * 100.0 / roles.len() as f64).floor() / 100.0);
    if each == Some(0.0) {
        return Err(Failure::usage("that budget is under a cent for each bot"));
    }
    let costs = Costs::kept(call, usage::since(7)).ok();
    let costs = costs.zip(Crew::load(call).ok());
    let mut taken = avatar::taken(&bots);
    let mut members = Vec::new();
    for (role, name) in roles.into_iter().zip(names) {
        let of = &all["roles"][&role];
        let (agent, model) = runs(call, config, project, &role, &agents)?;
        let template = template(call, &name, of, project.is_empty())?;
        let wanted = of["avatar"].as_str().or(template["avatar"].as_str());
        let face = match wanted.filter(|face| !taken.iter().any(|t| t == face)) {
            Some(face) => face.to_owned(),
            None => {
                let taken: Vec<&str> = taken.iter().map(String::as_str).collect();
                avatar::pick(&name, &taken)
            }
        };
        taken.push(face.clone());
        let (workers, usd) = (
            of["maxWorkers"].to_string(),
            each.map(|usd| usd.to_string()),
        );
        let mut fields = vec![
            ("project", project),
            ("avatar", face.as_str()),
            ("maxWorkers", workers.as_str()),
            ("agent", agent.as_str()),
        ];
        fields.extend(model.as_deref().map(|model| ("model", model)));
        fields.extend(usd.as_deref().map(|usd| ("budgetUsdPerWeek", usd)));
        let given = New {
            name: Some(&name),
            fields,
            ..New::default()
        };
        let plan = make::plan(call, config, &template, given, &[], false)
            .map_err(|failure| said_of(&role, failure));
        let mut row = json!({"role": role, "name": name, "does": of["does"], "avatar": face,
            "agent": agent});
        let (bot, _) = match &plan {
            Ok(plan) => plan.said(),
            Err(failure) => {
                row["problem"] = json!(failure.message);
                members.push(Member {
                    role,
                    name,
                    plan,
                    row,
                });
                continue;
            }
        };
        let expected = costs
            .as_ref()
            .and_then(|(costs, crew)| usage::like(costs, crew, &bots, &bot));
        let more = json!({"model": bot.get("model"),
            "permissionMode": bot["permissionMode"],
            "maxWorkers": bot["maxWorkers"], "budgetUsdPerWeek": each,
            "expectedUsdPerWeek": expected, "purpose": bot["purpose"],
            "rules": bot["rules"].as_array().map_or(0, Vec::len)});
        for (key, value) in more.as_object().into_iter().flatten() {
            row[key] = value.clone();
        }
        members.push(Member {
            role,
            name,
            plan,
            row,
        });
    }
    Ok(Team {
        name,
        rules: all["rules"].as_str().unwrap_or_default().to_owned(),
        members,
        shared,
    })
}

fn said_of(role: &str, mut failure: Failure) -> Failure {
    failure.message = format!("the {role}: {}", failure.message);
    failure
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_role_of_a_team_is_there_with_its_words_and_a_limit() {
        let all = shipped().unwrap();
        let rules = all["rules"].as_str().unwrap();
        assert!(rules.chars().count() <= groups::store::RULES_CHARS);
        for team in all["teams"].as_array().unwrap() {
            for role in team["roles"].as_array().unwrap() {
                let of = &all["roles"][role.as_str().unwrap()];
                assert!(
                    of["purpose"].is_string() && of["does"].is_string(),
                    "{role}"
                );
                assert!(of["maxWorkers"].as_u64() > Some(0), "{role} has no limit");
                if let Some(face) = of["avatar"].as_str() {
                    avatar::checked(&Value::Null, face).unwrap();
                }
            }
        }
    }
}
