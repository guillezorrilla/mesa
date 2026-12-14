//! `mesa prs merge` (prs/merge.ts `mergeAction` over github-merge.ts): the PR by project and
//! number, or by its GitHub URL; refused in a review session, off GitHub, closed or merged, and
//! (unless --yes) when it conflicts or a check fails; then `gh pr merge` at the head it read,
//! or auto-merge on or off, kept as a merge receipt. The CLI's flag checks are checks.rs's.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{fail, fail_with, usage_error};

const QUERY: &str = "query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      state mergeable headRefOid
      commits(last: 1) { nodes { commit { statusCheckRollup { state } } } }
    }
  }
}";

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(merged(call))
}

/// What the merge could not read on its own, as an internal error.
fn unsure(json: bool, what: &str) -> ExitCode {
    fail(
        json,
        "internal",
        &format!("mesa prs merge could not read {what}"),
    )
}

/// `mergeAction` and the CLI's answer.
fn merged(call: &Call) -> ExitCode {
    let json = call.json;
    let given = |f: &str| call.values.given(f);
    let method = ["squash", "merge", "rebase"]
        .into_iter()
        .find(|m| given(m))
        .unwrap_or("squash");
    let auto = if given("auto") {
        Some("on")
    } else if given("disable-auto") {
        Some("off")
    } else {
        None
    };
    let sessions = crate::profile::path_of(call, "sessions");
    let sessions = std::path::Path::new(&sessions);
    let Some((session, _)) = crate::records::caller(&crate::profile::current(call), sessions)
    else {
        let id = crate::profile::window_id().unwrap_or_default();
        return crate::units::profile_paths::unreadable(sessions, &id).answer(json);
    };
    let text = |k: &str| {
        session
            .as_ref()
            .and_then(|s| s.get(k))
            .and_then(Value::as_str)
    };
    let (pr, number) = (call.arg("pr"), call.one("number"));
    // prOrUrl: a URL alone (URL.canParse, WHATWG); else prTarget, where a number alone names the
    // caller session's project (callerProject), then wholeNumber.
    let url = number.is_none() && url::Url::parse(pr).is_ok();
    let named = match number {
        Some(n) => Some((pr.to_owned(), n)),
        None if url => None,
        None => match text("project").filter(|p| *p != crate::launch::GENERAL) {
            Some(p) => Some((p.to_owned(), pr)),
            None => return usage_error(json, "pass the project: <project> <number>"),
        },
    };
    let named = match named.map(|(p, n)| {
        (
            p,
            crate::checks::whole_number(n)
                .then(|| crate::schema::js_trim(n).parse::<f64>().ok())
                .flatten(),
            n,
        )
    }) {
        Some((p, Some(x), _)) => Some((p, x)),
        Some((_, None, n)) => {
            let message = format!("number must be a whole number, not {n}");
            return usage_error(json, &message);
        }
        None => None,
    };
    if session
        .as_ref()
        .is_some_and(|s| crate::js_json::truthy(s.get("review").unwrap_or(&Value::Null)))
    {
        let message = format!(
            "review session {} cannot merge; a person merges",
            text("id").unwrap_or_default()
        );
        return usage_error(json, &message);
    }
    // targetOf: a URL's project is the one whose origin is its repo.
    let (project, number) = match named {
        Some(named) => named,
        None => match url_target(call, pr) {
            Ok(target) => target,
            Err(code) => return code,
        },
    };
    let (provider, repo) = match reach(call, &project) {
        Ok(found) => found,
        Err(code) => return code,
    };
    if provider != "github" {
        let message = format!("{project} is on Bitbucket; Mesa merges through gh only");
        return usage_error(json, &message);
    }
    // A GitHub origin's repo is `owner/name`.
    let (owner, name) = repo.split_once('/').unwrap_or((&repo, ""));
    let args = [
        "api".to_owned(),
        "graphql".into(),
        "-f".into(),
        format!("query={QUERY}"),
        "-f".into(),
        format!("owner={owner}"),
        "-f".into(),
        format!("name={name}"),
        "-F".into(),
        format!("number={}", crate::js_json::number_text(number)),
    ];
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let Some(read) = crate::process::run("gh", &args, 30) else {
        let message = format!("gh timeout: Command failed: gh {}", args.join(" "));
        return fail(json, "internal", &format!("{message}; see mesa prs setup"));
    };
    let state = if read.ok {
        crate::js_json::parse(&read.stdout)
            .flatten()
            .as_ref()
            .and_then(merge_state)
    } else {
        None
    };
    let Some((state, mergeable, checks, head)) = state else {
        let why = if read.ok {
            "gh invalid-data".to_owned()
        } else {
            failed(&read, &args)
        };
        return fail(json, "internal", &format!("{why}; see mesa prs setup"));
    };
    let pr_name = format!("{project} #{}", crate::js_json::number_text(number));
    if state != "open" {
        return usage_error(json, &format!("{pr_name} is {state}"));
    }
    let refused = match auto {
        Some("off") => None,
        _ if mergeable == "conflicting" => Some("conflicting"),
        _ if checks == "failing" => Some("checks-failing"),
        _ => None,
    };
    if let Some(r) = refused
        && !given("yes")
    {
        let why = if r == "conflicting" {
            "conflicts with its base"
        } else {
            "has failing checks"
        };
        let message = format!("{pr_name} {why}; confirm to merge anyway (--yes)");
        let details = json!({"refused": r, "checks": checks, "mergeable": mergeable});
        return fail_with(json, "usage", &message, Some(details));
    }
    let caller = text("id")
        .or(call.values.value("caller").filter(|c| !c.is_empty()))
        .unwrap_or("cli")
        .to_owned();
    // The receipt's vault, settled before gh merges anything.
    let vault = crate::receipt_write::vault_for(call)
        .unwrap_or_else(|| Err("no receipt: the vault could not be read".into()));
    let profile = crate::profile::current(call);
    let argv = crate::dispatch::argv().unwrap_or_default();
    let n = crate::js_json::number_text(number);
    let mut merge = vec!["pr", "merge", &n, "--repo", &repo];
    let (flag, head_flag) = (format!("--{method}"), "--match-head-commit");
    match auto {
        Some("off") => merge.push("--disable-auto"),
        Some(_) => merge.extend(["--auto", &flag, head_flag, &head]),
        None => merge.extend([flag.as_str(), head_flag, &head]),
    }
    let done = crate::process::run("gh", &merge, 60);
    let failure = match &done {
        Some(ran) if ran.ok => None,
        Some(ran) => Some(failed(ran, &merge)),
        // shortcut: past 60 s gh's own words are lost here; core adds execFile's message.
        None => Some(format!(
            "gh timeout: Command failed: gh {}",
            merge.join(" ")
        )),
    };
    if let Some(why) = failure {
        if auto == Some("on") && auto_not_allowed(&why) {
            let message = format!(
                "{repo} does not allow auto-merge; turn on \"Allow auto-merge\" in its GitHub Settings > General"
            );
            return usage_error(json, &message);
        }
        return fail(json, "internal", &why);
    }
    let auto_merge = if auto == Some("on") {
        json!(method)
    } else {
        Value::Null
    };
    let number = crate::js_json::number(number);
    let data = json!({"project": project, "number": number, "method": method, "head": head, "checks": checks, "autoMerge": auto_merge});
    let mut inputs = Map::new();
    inputs.insert("project".into(), json!(project));
    inputs.insert("number".into(), json!(number));
    inputs.insert("method".into(), json!(method));
    inputs.insert("caller".into(), json!(caller));
    if let Some(a) = auto {
        inputs.insert("auto".into(), json!(a));
    }
    if let Some(r) = refused {
        inputs.insert("confirmed".into(), json!(r));
    }
    let summary = match auto {
        Some("on") => format!("Turned on auto-merge for {pr_name} ({method})"),
        Some(_) => format!("Turned off auto-merge for {pr_name}"),
        None => format!("Merged {pr_name} ({method})"),
    };
    let action = crate::receipt_write::Action {
        kind_type: "action",
        kind: "merge",
        summary,
        project: Some(project.clone()),
        inputs: Value::Object(inputs),
        outputs: json!({"provider": provider, "repo": repo, "head": head}),
        ..Default::default()
    };
    let kept = crate::receipt_write::kept(vault, &profile, &argv, action);
    let text = match auto {
        Some("on") => {
            format!("Auto-merge on for {pr_name} ({method}): GitHub merges it once checks pass")
        }
        Some(_) => format!("Auto-merge off for {pr_name}"),
        None => format!(
            "Merged {pr_name} ({method}) at {}",
            head.chars().take(7).collect::<String>()
        ),
    };
    crate::receipt_write::recorded(json, data, &text, kept)
}

/// `failure` of a run that failed: `gh failed` and why, execFile's message when it said nothing.
fn failed(ran: &crate::process::Ran, args: &[&str]) -> String {
    let detail = ran.detail().map(str::to_owned).unwrap_or_else(|| {
        crate::schema::js_trim(&format!("Command failed: gh {}", args.join(" "))).to_owned()
    });
    format!("gh failed: {detail}")
}

/// AUTO_NOT_ALLOWED: `/auto.?merge is not allowed/i`.
fn auto_not_allowed(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.match_indices("auto").any(|(at, _)| {
        let rest = &lower[at + 4..];
        let rest = rest.strip_prefix("merge").or_else(|| {
            let mut chars = rest.chars();
            chars.next().filter(|c| *c != '\n')?;
            chars.as_str().strip_prefix("merge")
        });
        rest.is_some_and(|r| r.starts_with(" is not allowed"))
    })
}

/// `mergeStateGithub`'s schema: state, mergeable, the checks rolled up (`checksOf`), head.
fn merge_state(raw: &Value) -> Option<(String, String, Value, String)> {
    let pr = raw.get("data")?.get("repository")?.get("pullRequest")?;
    let state = pr.get("state")?.as_str()?;
    let mergeable = pr.get("mergeable")?.as_str()?;
    if !["OPEN", "MERGED", "CLOSED"].contains(&state)
        || !["MERGEABLE", "CONFLICTING", "UNKNOWN"].contains(&mergeable)
    {
        return None;
    }
    let head = pr.get("headRefOid")?.as_str()?.to_owned();
    let nodes = pr.get("commits")?.get("nodes")?.as_array()?;
    let mut rollups = Vec::new();
    for n in nodes {
        match n.get("commit")?.as_object()?.get("statusCheckRollup")? {
            Value::Null => rollups.push(None),
            r => rollups.push(Some(r.as_object()?.get("state")?.as_str()?)),
        }
    }
    let checks = match rollups.first().copied().flatten() {
        Some("SUCCESS") => json!("passing"),
        Some("FAILURE" | "ERROR") => json!("failing"),
        Some("PENDING" | "EXPECTED") => json!("pending"),
        _ => Value::Null,
    };
    Some((state.to_lowercase(), mergeable.to_lowercase(), checks, head))
}

/// `reach`: the project's provider and repo from its origin; refused when it has none.
fn reach(call: &Call, project: &str) -> Result<(&'static str, String), ExitCode> {
    let rows = projects(call)?;
    let Some((_, found)) = rows.into_iter().find(|(n, _)| n == project) else {
        let message = format!("no project named {project}");
        return Err(fail(call.json, "not_found", &message));
    };
    found.ok_or_else(|| {
        let message = format!("{project}'s origin remote is not on GitHub or Bitbucket");
        usage_error(call.json, &message)
    })
}

/// `projects()`: each registered project's provider and repo, from its origin.
/// A registered project's name, and its provider and repo when its origin has them.
type Reached = (String, Option<(&'static str, String)>);

fn projects(call: &Call) -> Result<Vec<Reached>, ExitCode> {
    crate::prs::projects(call, None)
        .unwrap_or_else(|| Err(unsure(call.json, "the projects' remotes")))
}

/// `targetOf` a URL: WHATWG's parse (the url crate), a github.com host, and a path
/// `githubPullLink` reads (PULL_PATH); then the project whose origin is its repo.
fn url_target(call: &Call, url: &str) -> Result<(String, f64), ExitCode> {
    let parsed = url::Url::parse(crate::schema::js_trim(url)).ok();
    let link = parsed
        .as_ref()
        .filter(|u| u.host_str() == Some("github.com"))
        .and_then(|u| pull_link(u.path()));
    let Some((owner, repo, number)) = link else {
        let message = format!("{url} is not a GitHub pull request URL");
        return Err(usage_error(call.json, &message));
    };
    let rows = projects(call)?;
    // projectOf runs core's projects(), which probes each provider's CLI.
    let mut probed: Vec<&str> = Vec::new();
    for (_, found) in &rows {
        if let Some((p, _)) = found
            && !probed.contains(p)
        {
            let (cli, auth, ..) = crate::prs::cli_of(p);
            // The probe's own outcome does not change which project is named.
            let _ = crate::cli_state::cli_state(cli, auth);
            probed.push(p);
        }
    }
    let wanted = format!("{owner}/{repo}").to_lowercase();
    let project = rows
        .iter()
        .find(|(_, f)| f.as_ref().is_some_and(|(_, r)| r.to_lowercase() == wanted));
    match project {
        Some((name, _)) => Ok((name.clone(), number)),
        None => Err(fail(
            call.json,
            "not_found",
            &format!("no registered project is {owner}/{repo}"),
        )),
    }
}

/// PULL_PATH: `^/(OWNER)/(REPO)/pull/(\d+)/?$` on a pathname; the number as `Number` reads it.
fn pull_link(path: &str) -> Option<(&str, &str, f64)> {
    let path = path.strip_prefix('/')?;
    let path = path.strip_suffix('/').unwrap_or(path);
    let [owner, repo, "pull", number] = path.split('/').collect::<Vec<_>>()[..] else {
        return None;
    };
    let b = owner.as_bytes();
    let owner_ok = !b.is_empty()
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-')
        && b[0] != b'-'
        && b[b.len() - 1] != b'-';
    let repo_ok = !repo.is_empty()
        && repo
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
    let digits = !number.is_empty() && number.bytes().all(|c| c.is_ascii_digit());
    (owner_ok && repo_ok && digits).then(|| (owner, repo, number.parse().unwrap_or(f64::INFINITY)))
}
