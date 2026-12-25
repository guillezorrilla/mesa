//! The argument checks a command makes before it reads or writes anything, in the CLI's `run` or
//! first thing in core, each refused as the original throws it: a usage error.

use std::io::IsTerminal;
use std::process::ExitCode;

use crate::cli::dispatch::Call;
use crate::cli::output::usage_error;

/// The usage error `call` gets before anything else runs, or `None` when its checks pass.
pub fn refuse(call: &Call) -> Option<ExitCode> {
    match refusal(call) {
        Ok(message) => message.map(|m| usage_error(call.json, &m)),
        Err(code) => Some(code),
    }
}

/// A flag the command requires: the prelude has refused a call without it.
fn required<'a>(call: &'a Call, name: &str) -> &'a str {
    call.values.value(name).unwrap_or_default()
}

/// Whether a flag is given with a value that says something.
fn truthy_flag(call: &Call, name: &str) -> bool {
    !required(call, name).is_empty()
}

/// `refuse`'s message, none when the checks pass, or another answer first (the config's error).
fn refusal(call: &Call) -> Result<Option<String>, ExitCode> {
    let given = |flag: &str| call.values.given(flag);
    // JS truthiness of an optional argument: absent or empty is false.
    let truthy = |arg: &str| call.one(arg).is_some_and(|v| !v.is_empty());
    let message: String = match call.name.as_str() {
        "notifications clear" | "notifications read" if given("all") == truthy("id") => {
            "give one inbox item id or --all".into()
        }
        "progress" if given("clear") == call.one("text").is_some() => {
            "pass either the text or --clear".into()
        }
        "rename" if given("auto") == call.one("name").is_some() => {
            "pass either a name or --auto".into()
        }
        "resume" if given("all") == truthy("session") => "name a session, or pass --all".into(),
        "resume" if given("interrupted") && !given("all") => "--interrupted needs --all".into(),
        "projects set" if given("unset") == call.one("value").is_some() => {
            "give a value, or --unset to remove the override".into()
        }
        "tickets"
            if call.one("project").is_some()
                && ["tracker", "scope", "view", "with-session", "mine", "after"]
                    .into_iter()
                    .any(given) =>
        {
            "a project lists its followed views: leave it out to list by tracker, scope or view"
                .into()
        }
        "tickets fields set" if !call.rest("ids").is_empty() == given("clear") => {
            "name the fields by id, or pass --clear".into()
        }
        "tickets prompt" if truthy("name") == given("clear") => {
            "name a saved prompt, or pass --clear".into()
        }
        "logs counts" if !given("project") => {
            "name the metric's GCP project: --project <id>".into()
        }
        "vault context" | "vault goals" if truthy("project") == given("general") => {
            "pass a project or --general, not both".into()
        }
        "worktrees sweep" if given("after") && !given("preview") => {
            "--after needs --preview".into()
        }
        "worktrees apply" | "worktrees preview" => {
            let action = required(call, "action");
            if !["remove", "recycle", "trash", "cleanup"].contains(&action) {
                "action must be remove, recycle, trash, or cleanup".into()
            } else if given("stale") && (action != "remove" || truthy("checkout") || given("force"))
            {
                "--stale goes with --action remove, with no checkout and no --force".into()
            } else if !given("stale") && (given("only") || given("idle")) {
                "--only and --idle need --stale".into()
            } else {
                return Ok(None);
            }
        }
        "decisions key remove" | "decisions key set" => {
            // key set asks at a terminal before it names a bad provider: decisions/key_set.rs does both.
            if call.name == "decisions key set" && std::io::stdin().is_terminal() {
                return Ok(None);
            }
            let key = call.arg("provider");
            if ["typesafe", "cloudflare"].contains(&key) {
                return Ok(None);
            }
            format!("unknown key {key}; one of typesafe, cloudflare")
        }
        "decisions use" => {
            let model = call.arg("model");
            if ["jev", "clef", "none"].contains(&model) {
                return Ok(None);
            }
            format!("unknown model {model}; one of jev, clef, none")
        }
        "sources browse" | "sources connect" | "sources disconnect" => {
            let source = call.arg("source");
            if ["atlassian", "notion", "clickup", "linear", "github"].contains(&source) {
                return Ok(None);
            }
            format!("unknown source {source}; one of atlassian, notion, clickup, linear, github")
        }
        // A ref with a provider: prefix is read apart; a bare one is a Jira key.
        "tickets assign" | "tickets progress" | "tickets move" | "tickets statuses"
        | "tickets comment" | "tickets show" | "tickets activity" => {
            let key = call.arg("key");
            if key.contains(':') || jira_key(crate::shared::formats::schema::js_trim(key)) {
                return Ok(None);
            }
            format!("{key} is not a Jira issue key")
        }
        "tickets repo" => {
            let repo = call.arg("repo");
            if repo_name(repo) {
                return Ok(None);
            }
            format!("{repo} is not a repo: owner/repo")
        }
        // nativeDeps() opens the profile first.
        "history search" if call.rest("words").is_empty() => {
            match crate::profile::config::loaded(call) {
                Err(code) => return Err(code),
                Ok(_) => "conversation search needs 2-200 characters".into(),
            }
        }
        "import" if call.rest("links").is_empty() => "give one link or more to import".into(),
        // `new URL` throws on any string without a scheme.
        "browser external" if !call.arg("url").contains(':') => {
            "browser URL must be complete".into()
        }
        "projects clone" if !call.arg("url").contains(':') => {
            "expected an HTTPS or SSH repository URL".into()
        }
        "workflow" => {
            let status = call.arg("status");
            if ["todo", "in-progress", "review", "done", "clear"].contains(&status) {
                return Ok(None);
            }
            "workflow status must be todo, in-progress, review, done, or clear".into()
        }
        "report" => {
            let kind = call.arg("kind");
            if ["done", "failed", "blocked", "question"].contains(&kind) {
                return Ok(None);
            }
            format!("report done, failed, blocked or question, not {kind}")
        }
        "dependency" if !given("parent") && !given("after") => {
            "pass a parent or a queued wait target".into()
        }
        // Core asks the window's environment for the session before anything else.
        "progress" | "decisions context" | "decisions on" | "decisions off"
        | "decisions prepare" | "decisions status"
            if !given("session") && crate::profile::context::window_id().is_none() =>
        {
            "not in a Mesa session: name one with --session <id>".into()
        }
        "decisions advise" => {
            let site = call.arg("site");
            if site == "next-step" || site == "evidence" {
                return Ok(None);
            }
            format!("advise next-step or evidence, not {site}")
        }
        "sessions view" => {
            let view = call.arg("view");
            if view == "terminal" || view == "structured" {
                return Ok(None);
            }
            "view must be terminal or structured".into()
        }
        "skills set" => {
            let enabled = required(call, "enabled");
            if enabled == "true" || enabled == "false" {
                return Ok(None);
            }
            "--enabled must be true or false".into()
        }
        "review notes add" => {
            let digits = |v: &str| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit());
            let line = required(call, "line");
            let end = call.values.value("end");
            if !digits(line) {
                "--line must be a whole number".into()
            } else if end.is_some_and(|e| !digits(e)) {
                "--end must be a whole number".into()
            } else {
                return Ok(None);
            }
        }
        "resize" => {
            let bad = [("cols", call.arg("cols")), ("rows", call.arg("rows"))]
                .into_iter()
                .find(|(_, v)| !whole_number(v));
            let Some((name, v)) = bad else {
                return Ok(None);
            };
            format!("{name} must be a whole number, not {v}")
        }
        "prs start" if given("post") && given("drafts") => "pass one of --drafts and --post".into(),
        "prs show" | "prs drafts" | "prs edit-draft" | "prs discard" | "prs resolve"
        | "prs ask" | "prs keep" | "prs finish" | "prs start" => {
            match not_whole(call.arg("number")) {
                Some(message) => message,
                None => return Ok(None),
            }
        }
        "prs checks" => match call.one("number") {
            None if !truthy_flag(call, "branch") => {
                "pass the pull request's number or --branch <branch>".into()
            }
            Some(_) if given("branch") => "pass a number or --branch, not both".into(),
            Some(number) if !whole_number(number) => {
                format!("number must be a whole number, not {number}")
            }
            _ => return Ok(None),
        },
        "prs send" if truthy_flag(call, "comment") == truthy_flag(call, "log") => {
            "pass one of --comment and --log".into()
        }
        "prs send" => match not_whole(call.arg("number")) {
            Some(message) => message,
            None => return Ok(None),
        },
        "prs draft" | "prs publish" | "prs verdict" => match pr_target(call.one("number")) {
            Some(message) => message,
            None => return Ok(None),
        },
        "prs merge" => {
            let methods = ["squash", "merge", "rebase", "fast-forward"]
                .iter()
                .filter(|m| given(m))
                .count();
            let caller = call.values.value("caller").unwrap_or_default();
            if methods > 1 {
                "pass one of --squash, --merge, --rebase and --fast-forward".into()
            } else if given("auto") && given("disable-auto") {
                "pass one of --auto and --disable-auto".into()
            } else if given("disable-auto") && methods > 0 {
                "--disable-auto takes no merge method".into()
            } else if !caller.is_empty() && !["cli", "app", "phone"].contains(&caller) {
                "--caller must be one of cli, app, phone".into()
            } else if call.one("number").is_none() && call.arg("pr").contains(':') {
                // A pull request's URL (URL.canParse) is prs/merge.rs's to read.
                return Ok(None);
            } else {
                match pr_target(call.one("number")) {
                    Some(message) => message,
                    None => return Ok(None),
                }
            }
        }
        // gates.create's checks, before it reads the caller or the tasks file.
        "gates create" => {
            let question = crate::shared::formats::schema::js_trim(call.arg("question"));
            let options: Vec<&str> = call
                .values
                .value("options")
                .unwrap_or_default()
                .split(',')
                .map(crate::shared::formats::schema::js_trim)
                .filter(|o| !o.is_empty())
                .collect();
            let len = |s: &str| s.encode_utf16().count();
            let mut seen = std::collections::HashSet::new();
            if question.is_empty() {
                "say what the person must decide".into()
            } else if len(question) > 1_000 {
                "a gate question is at most 1000 characters".into()
            } else if !(2..=8).contains(&options.len()) {
                "offer 2 to 8 options".into()
            } else if options.iter().any(|o| len(o) > 80) {
                "each option is 1 to 80 characters".into()
            } else if !options.iter().all(|o| seen.insert(*o)) {
                "each option must differ from the others".into()
            } else if let Some(option) = call.values.value("recommend")
                && !options.contains(&crate::shared::formats::schema::js_trim(option))
            {
                format!("--recommend is one of the options, not {option}")
            } else {
                return Ok(None);
            }
        }
        // Only a terminal, and not --json, has a person to confirm.
        "profile remove" if !given("yes") && (call.json || !std::io::stdin().is_terminal()) => {
            format!(
                "confirm with mesa profile remove {} --yes",
                call.arg("name")
            )
        }
        "prs diff" | "prs file" => {
            let number = call.arg("number");
            if whole_number(number) {
                return Ok(None);
            }
            format!("number must be a whole number, not {number}")
        }
        _ => return Ok(None),
    };
    Ok(Some(message))
}

/// `KEY` in core's tickets/jira-provider.ts: `/^[A-Za-z][A-Za-z0-9_]*-\d+$/`.
pub(crate) fn jira_key(key: &str) -> bool {
    let Some((project, number)) = key.rsplit_once('-') else {
        return false;
    };
    let mut head = project.bytes();
    head.next().is_some_and(|b| b.is_ascii_alphabetic())
        && head.all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
}

/// `isRepoName` in core's sources/github.ts: an owner (alphanumerics, inner hyphens) / a repo.
fn repo_name(name: &str) -> bool {
    let Some((owner, repo)) = name.split_once('/') else {
        return false;
    };
    let owner_ok = !owner.is_empty()
        && owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !owner.starts_with('-')
        && !owner.ends_with('-');
    let repo_ok = !repo.is_empty()
        && repo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    owner_ok && repo_ok
}

/// `wholeNumber` in the CLI's input/flags.ts: digits once trimmed, and a safe integer.
/// `wholeNumber(value, 'number')`'s refusal, or `None` when it passes.
fn not_whole(value: &str) -> Option<String> {
    (!whole_number(value)).then(|| format!("number must be a whole number, not {value}"))
}

/// `prTarget`: the number, or with none the project of the Mesa session this runs in, which
/// outside a Mesa window is a usage error (inside one the original reads the session).
fn pr_target(number: Option<&str>) -> Option<String> {
    match number {
        Some(n) => not_whole(n),
        None if crate::profile::context::window_id().is_some() => None,
        None => Some("pass the project: <project> <number>".into()),
    }
}

pub(crate) fn whole_number(value: &str) -> bool {
    let t = crate::shared::formats::schema::js_trim(value);
    !t.is_empty()
        && t.bytes().all(|b| b.is_ascii_digit())
        && t.parse::<f64>().is_ok_and(|n| n <= 9_007_199_254_740_991.0)
}

#[cfg(test)]
mod tests {
    use super::{jira_key, repo_name, whole_number};

    #[test]
    fn jira_keys_and_repo_names_follow_cores_patterns() {
        assert!(jira_key("LC-12"));
        assert!(jira_key("a_1-7"));
        assert!(!jira_key("x"));
        assert!(!jira_key("1A-2"));
        assert!(!jira_key("LC-"));
        assert!(!jira_key("LC-1a"));
        assert!(repo_name("owner/repo.js"));
        assert!(repo_name("a-b/c_d"));
        assert!(!repo_name("x"));
        assert!(!repo_name("-a/b"));
        assert!(!repo_name("a/b/c"));
    }

    #[test]
    fn whole_numbers_are_trimmed_digits_within_the_safe_range() {
        assert!(whole_number(" 120 "));
        assert!(whole_number("007"));
        assert!(whole_number("9007199254740991"));
        assert!(!whole_number("9007199254740992"));
        assert!(!whole_number("x"));
        assert!(!whole_number("-1"));
        assert!(!whole_number("1.5"));
        assert!(!whole_number(""));
    }
}
