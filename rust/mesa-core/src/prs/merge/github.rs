//! A merge on GitHub: what the repository allows and its rules wait for, and `gh pr merge`.

use serde_json::Value;

use super::method::Method;
use super::rules::{Rules, State};
use crate::impact::report::counted;
use crate::prs::checks::row::{github_check, github_rollup};
use crate::prs::reach::failure::{ReadFailure, stdout_of};
use crate::prs::reach::github::{gh_graphql, nodes, repo_vars, text};

/// What `rules` reads, of a repository and of its pull request `$number`.
/// shortcut: the first 100 checks and threads; page through them when a longer one is met.
pub(in crate::prs) const MERGE_FACTS: &str = "fragment MergeRules on Repository {
  viewerPermission viewerDefaultMergeMethod
  squashMergeAllowed mergeCommitAllowed rebaseMergeAllowed autoMergeAllowed
}
fragment MergeGate on PullRequest {
  isDraft mergeStateStatus reviewDecision baseRefName
  baseRef { refUpdateRule { requiresConversationResolution } }
  gate: commits(last: 1) { nodes { commit { statusCheckRollup { contexts(first: 100) { nodes {
    __typename
    ... on CheckRun { name status conclusion isRequired(pullRequestNumber: $number) }
    ... on StatusContext { context state isRequired(pullRequestNumber: $number) }
  } } } } } }
  talks: reviewThreads(first: 100) { nodes { isResolved } }
}
";

const QUERY: &str = "query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    ...MergeRules
    pullRequest(number: $number) {
      state mergeable headRefOid url
      ...MergeGate
      commits(last: 1) { nodes { commit { statusCheckRollup { state } } } }
    }
  }
}
";

pub(super) fn state(repo: &str, number: f64) -> Result<State, ReadFailure> {
    let (owner, name) = repo_vars(repo);
    let raw = gh_graphql(
        repo,
        &format!("{QUERY}{MERGE_FACTS}"),
        &[("owner", owner), ("name", name)],
        &[("number", number)],
    )?;
    state_of(&raw["data"]["repository"]).ok_or(("invalid-data", None))
}

fn state_of(repository: &Value) -> Option<State> {
    let pr = repository.get("pullRequest")?;
    let state = text(pr, "state")?;
    let mergeable = text(pr, "mergeable")?;
    if !["OPEN", "MERGED", "CLOSED"].contains(&state.as_str())
        || !["MERGEABLE", "CONFLICTING", "UNKNOWN"].contains(&mergeable.as_str())
    {
        return None;
    }
    let rollup = match nodes(pr.get("commits")?)?.first() {
        None => None,
        Some(node) => match node.get("commit")?.get("statusCheckRollup")? {
            Value::Null => None,
            rollup => Some(text(rollup, "state")?),
        },
    };
    Some(State {
        state: state.to_lowercase(),
        mergeable: mergeable.to_lowercase(),
        checks: github_rollup(rollup.as_deref()),
        head: text(pr, "headRefOid")?,
        url: text(pr, "url")?,
        rules: rules(repository, pr),
    })
}

/// The rules of `repository` for its pull request `pr`, each read with MERGE_FACTS.
pub(in crate::prs) fn rules(repository: &Value, pr: &Value) -> Rules {
    let allowed = |key: &str, method| Some((repository[key].as_bool()?, method));
    let methods = [
        allowed("squashMergeAllowed", Method::Squash),
        allowed("mergeCommitAllowed", Method::Merge),
        allowed("rebaseMergeAllowed", Method::Rebase),
    ];
    let methods: Option<Vec<(bool, Method)>> = methods.into_iter().collect();
    let methods: Option<Vec<Method>> =
        methods.map(|all| all.into_iter().filter(|m| m.0).map(|m| m.1).collect());
    let named = repository["viewerDefaultMergeMethod"].as_str();
    let named = named.and_then(Method::of_github);
    let method = match &methods {
        Some(all) => named
            .filter(|m| all.contains(m))
            .or_else(|| all.first().copied()),
        None => named,
    };
    Rules {
        may: may_merge(repository),
        methods,
        method,
        elsewhere: None,
        auto: repository["autoMergeAllowed"] == true,
        blocked: pr["mergeStateStatus"].is_string().then(|| blocked(pr)),
    }
}

/// Whether my part in `repository` lets me merge there.
pub(in crate::prs) fn may_merge(repository: &Value) -> Option<bool> {
    let part = repository["viewerPermission"].as_str()?;
    Some(["ADMIN", "MAINTAIN", "WRITE"].contains(&part))
}

/// Why GitHub's rules hold `pr` back, a sentence each.
fn blocked(pr: &Value) -> Vec<String> {
    let mut why = Vec::new();
    if pr["isDraft"] == true {
        why.push("It is still a draft.".to_owned());
    }
    let base = pr["baseRefName"].as_str().unwrap_or("its base");
    match pr["mergeStateStatus"].as_str() {
        Some("BEHIND") => {
            why.push(format!(
                "It has to be brought up to date with {base} first."
            ));
            return why;
        }
        Some("BLOCKED") => {}
        _ => return why,
    }
    match pr["reviewDecision"].as_str() {
        Some("REVIEW_REQUIRED") => why.push("It needs an approving review.".into()),
        Some("CHANGES_REQUESTED") => why.push("A reviewer asked for changes.".into()),
        _ => {}
    }
    why.extend(required(pr, "failing", ("fails", "fail")));
    why.extend(required(
        pr,
        "pending",
        ("is not through", "are not through"),
    ));
    if pr["baseRef"]["refUpdateRule"]["requiresConversationResolution"] == true {
        let talks = nodes(&pr["talks"]).into_iter().flatten();
        match talks.filter(|t| t["isResolved"] == false).count() {
            0 => {}
            open => why.push(format!(
                "{} not resolved.",
                match open {
                    1 => "1 conversation is".to_owned(),
                    some => format!("{} are", counted(some, "conversation")),
                }
            )),
        }
    }
    if why.is_empty() {
        why.push(format!(
            "The rules of {base} are not met yet; its page on GitHub says which."
        ));
    }
    why
}

/// The required checks in `state`, named in one sentence.
fn required(pr: &Value, state: &str, (one, many): (&str, &str)) -> Option<String> {
    let head = nodes(&pr["gate"])?.first()?;
    let contexts = nodes(&head["commit"]["statusCheckRollup"]["contexts"])?;
    let mut names: Vec<String> = Vec::new();
    for check in contexts.iter().filter(|c| c["isRequired"] == true) {
        let Some(check) = github_check(check).filter(|c| c["state"] == state) else {
            continue;
        };
        let name = check["name"].as_str().unwrap_or_default().to_owned();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    match names.as_slice() {
        [] => None,
        [name] => Some(format!("The required check {name} {one}.")),
        some => Some(format!("The required checks {} {many}.", some.join(", "))),
    }
}

/// `gh pr merge` at `head`, which GitHub refuses once the branch has moved; with `auto`, GitHub does it
/// once the checks pass.
pub(super) fn merge(
    repo: &str,
    n: &str,
    method: Method,
    head: &str,
    auto: bool,
) -> Result<(), ReadFailure> {
    let flag = format!("--{}", method.name());
    let mut args = vec![flag.as_str(), "--match-head-commit", head];
    if auto {
        args.insert(0, "--auto");
    }
    gh_merge(repo, n, &args)
}

pub(super) fn auto_off(repo: &str, n: &str) -> Result<(), ReadFailure> {
    gh_merge(repo, n, &["--disable-auto"])
}

fn gh_merge(repo: &str, n: &str, how: &[&str]) -> Result<(), ReadFailure> {
    let args = [&["pr", "merge", n, "--repo", repo], how].concat();
    let ran = crate::code::programs::gh(repo, &args, 60).ok_or(("timeout", None))?;
    stdout_of(ran).map(|_| ())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn what_blocks_a_merge_is_said_in_sentences() {
        let check = |name: &str, done: &str, required: bool| {
            json!({"__typename": "CheckRun", "name": name, "status": "COMPLETED",
                "conclusion": done, "isRequired": required})
        };
        let mut pr = json!({"isDraft": false, "mergeStateStatus": "BLOCKED",
            "reviewDecision": "REVIEW_REQUIRED", "baseRefName": "main",
            "baseRef": {"refUpdateRule": {"requiresConversationResolution": true}},
            "gate": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
                check("build", "FAILURE", true), check("build", "FAILURE", true),
                check("lint", "FAILURE", true), check("spell", "FAILURE", false),
                {"__typename": "StatusContext", "context": "deploy", "state": "PENDING", "isRequired": true}]}}}}]},
            "talks": {"nodes": [{"isResolved": false}, {"isResolved": true}]}});
        assert_eq!(
            blocked(&pr),
            [
                "It needs an approving review.",
                "The required checks build, lint fail.",
                "The required check deploy is not through.",
                "1 conversation is not resolved."
            ]
        );
        // A state that lets it merge has nothing to say, whatever the rest is.
        pr["mergeStateStatus"] = json!("UNSTABLE");
        assert_eq!(blocked(&pr), [""; 0]);
        let unknown = json!({"mergeStateStatus": "BLOCKED", "baseRefName": "main"});
        assert_eq!(
            blocked(&unknown),
            ["The rules of main are not met yet; its page on GitHub says which."]
        );
    }
}
