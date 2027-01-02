//! `mesa automations pulls`: a project's open pull requests as a rule can limit them, and how many of them
//! the given limits leave, for the person who is writing the rule.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::automations::triggers::forges::{forge_of, from_bitbucket_fork};
use crate::automations::triggers::limits::{self, LIMITS};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::prs::reach::provider::{cli_of, probe};

/// The most pull requests one look lists: gh's and twg's own pages as the rules read them.
const GITHUB: usize = 100;
const BITBUCKET: usize = 50;

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let project = call.arg("project");
    crate::profile::config::opened(call)?;
    crate::projects::registry::registered_failure(call, project)?;
    let path = crate::sessions::start::launch::project_dir(call, project);
    let path = path.and_then(Result::ok).flatten();
    let Some((provider, repo)) = forge_of(path.as_deref()) else {
        let data = json!({"provider": null, "state": "no-forge"});
        let text = format!("{project} has no origin on GitHub or Bitbucket.");
        return Ok(say_data(call.json, &data, &text));
    };
    let mut data = json!({"provider": provider, "state": probe(provider)["state"],
        "hasLabels": limits::has_labels(provider)});
    if data["state"] != "ready" {
        let text = format!("{} is not ready; see mesa prs setup", cli_of(provider).0);
        return Ok(say_data(call.json, &data, &text));
    }
    let (found, more) = match read(provider, &repo) {
        Ok(read) => read,
        Err(reason) => {
            data["state"] = json!("unavailable");
            data["reason"] = json!(reason);
            let text = format!("could not read the pull requests of {project}: {reason}");
            return Ok(say_data(call.json, &data, &text));
        }
    };
    let wanted = LIMITS.iter().filter_map(|key| {
        let limit = call.values.value(key)?;
        Some(((*key).to_owned(), json!(limit)))
    });
    let wanted = Value::Object(wanted.collect::<Map<_, _>>());
    let matches = found.iter().filter(|pull| limits::within(&wanted, pull));
    data["matches"] = json!(matches.count());
    data["open"] = json!(found.len());
    data["more"] = json!(more);
    data["authors"] = known(found.iter().map(|pull| &pull["by"][0]));
    data["labels"] = known(
        found
            .iter()
            .flat_map(|pull| pull["labels"].as_array())
            .flatten(),
    );
    data["targets"] = known(found.iter().map(|pull| &pull["into"]));
    let text = format!(
        "{} of {} open pull requests match",
        data["matches"], data["open"]
    );
    Ok(say_data(call.json, &data, &text))
}

/// Each name once, in order.
fn known<'a>(names: impl Iterator<Item = &'a Value>) -> Value {
    let mut names: Vec<&str> = names.filter_map(Value::as_str).collect();
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();
    json!(names)
}

/// What a rule can limit each open pull request by, a fork's aside as none starts a rule, and whether
/// there may be more than one look lists.
fn read(provider: &str, repo: &str) -> Result<(Vec<Value>, bool), &'static str> {
    let why = |(reason, _)| reason;
    let (raw, most) = if provider == "github" {
        let limit = GITHUB.to_string();
        let list = [
            "pr", "list", "-R", repo, "--state", "open", "--limit", &limit,
        ];
        let fields = "author,labels,baseRefName,isCrossRepository";
        let args = [&list[..], &["--json", fields]].concat();
        let ran = crate::code::programs::gh(repo, &args, 30).ok_or("timeout")?;
        (
            crate::prs::reach::failure::json_of(ran).map_err(why)?,
            GITHUB,
        )
    } else {
        let limit = BITBUCKET.to_string();
        let query = ["bitbucket", "pull-requests", "query", "--repo", repo];
        let which = ["--state", "OPEN", "--limit", &limit];
        let raw = crate::prs::reach::bitbucket::twg(&[&query[..], &which].concat()).map_err(why)?;
        // twg wraps the list once there is more of it.
        (raw.get("values").unwrap_or(&raw).clone(), BITBUCKET)
    };
    let all = raw.as_array().ok_or("invalid-data")?;
    let own = all
        .iter()
        .filter(|pr| pr["isCrossRepository"] != true && !from_bitbucket_fork(pr));
    let own = own.map(|pr| limits::facts(provider, pr)).collect();
    Ok((own, all.len() >= most))
}
