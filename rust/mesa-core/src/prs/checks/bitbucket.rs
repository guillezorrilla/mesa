//! A Bitbucket pull request for `mesa prs checks`, read through `twg`: its build statuses, the steps
//! of each that is a pipeline, and its comments.

use serde_json::{Value, json};

use super::row::{bitbucket_check, check};
use super::{Found, Which};
use crate::bots::asks::mark::is_marked;
use crate::prs::reach::bitbucket::twg;
use crate::prs::reach::bitbucket::whole;
use crate::prs::reach::failure::ReadFailure;
use crate::prs::show::bitbucket_comments::{posted, root_of};
use crate::shared::formats::https_url::https_url;
use crate::shared::formats::js_json::number_text;

pub(super) fn read(repo: &str, which: &Which) -> Result<Option<Found>, ReadFailure> {
    let invalid = || ("invalid-data", None);
    let number = match which {
        Which::Number(number) => Some(number_text(*number)),
        Which::Branch(branch) => of_branch(repo, branch)?,
    };
    let Some(number) = number else {
        return Ok(None);
    };
    let raw = whole(repo, &number)?;
    let pr = crate::prs::list::bitbucket::facts(&raw, "").ok_or_else(invalid)?;
    let state = if pr.state == "open" && raw["draft"] == true {
        "draft"
    } else {
        pr.state
    };
    let statuses = raw["_statuses"].as_array().into_iter().flatten();
    Ok(Some(Found {
        pr: json!({"number": pr.number, "title": pr.title, "url": pr.url, "state": state,
            "branch": pr.branch, "base": raw["destination"]["branch"]["name"]}),
        checks: statuses.map(|s| build(repo, s)).collect(),
        comments: comments(raw["_comments"].as_array().map_or(&[], Vec::as_slice)),
    }))
}

/// The number of `branch`'s pull request: the open one, else the last merged.
/// shortcut: a declined one reads as none, as each state is a call of its own.
fn of_branch(repo: &str, branch: &str) -> Result<Option<String>, ReadFailure> {
    for state in ["OPEN", "MERGED"] {
        let found = twg(&[
            "bitbucket",
            "pull-requests",
            "query",
            "--source",
            branch,
            "--state",
            state,
            "--limit",
            "1",
            "--repo",
            repo,
        ])?;
        let ids = crate::prs::reach::bitbucket::open_ids(&found).ok_or(("invalid-data", None))?;
        if let Some(id) = ids.into_iter().next() {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// A build status as a check, with its steps when it is a pipeline of this repository.
fn build(repo: &str, status: &Value) -> Value {
    let mut check = bitbucket_check(status);
    let number = status["url"].as_str().and_then(|url| pipeline(repo, url));
    // Without its steps the build still shows, with its state and its link.
    if let Some(number) = number
        && let Ok(raw) = twg(&[
            "bitbucket",
            "pipeline",
            "get",
            "--pipeline",
            &number,
            "--repo",
            repo,
        ])
    {
        let steps = raw["steps"].as_array().into_iter().flatten();
        check["steps"] = json!(
            steps
                .enumerate()
                .map(|(i, s)| step(repo, &number, i, s))
                .collect::<Vec<_>>()
        );
        if let Some(ran) = raw["duration_in_seconds"].as_f64() {
            check["seconds"] = json!(ran.round() as i64);
        }
    }
    check
}

/// The build number in a pipeline's link, `.../results/<number>`.
fn pipeline(repo: &str, url: &str) -> Option<String> {
    let path = url.strip_prefix("https://bitbucket.org/")?;
    let path = path.strip_prefix(repo)?.strip_prefix('/')?;
    let (at, rest) = path.split_once("results/")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (at.contains("pipelines") && !digits.is_empty()).then_some(digits)
}

/// The page of a pipeline's step.
pub(super) fn step_page(repo: &str, pipeline: &str, uuid: &str) -> String {
    let uuid = uuid.trim_matches(['{', '}']);
    format!("https://bitbucket.org/{repo}/pipelines/results/{pipeline}/steps/%7B{uuid}%7D")
}

fn step(repo: &str, pipeline: &str, index: usize, s: &Value) -> Value {
    let state = match s["state"]["result"]["name"].as_str() {
        Some("SUCCESSFUL") => "passing",
        Some("NOT_RUN") => "skipped",
        Some(_) => "failing",
        None => "pending",
    };
    let numbered = format!("Step {}", index + 1);
    let name = s["name"].as_str().filter(|n| !n.is_empty());
    let uuid = s["uuid"].as_str().filter(|u| super::log::is_uuid(u));
    let url = uuid.map(|u| step_page(repo, pipeline, u));
    let mut step = check(name.unwrap_or(&numbered), state, url.as_deref());
    if let Some(uuid) = uuid
        && matches!(state, "passing" | "failing")
    {
        step["log"] = json!(format!("{pipeline}/{uuid}"));
    }
    if let Some(ran) = s["duration_in_seconds"].as_f64() {
        step["seconds"] = json!(ran.round() as i64);
    }
    step
}

/// Each thread others see: its first comment, with the answers to it.
fn comments(all: &[Value]) -> Vec<Value> {
    let posted = posted(all);
    let body = |c: &Value| c["content"]["raw"].as_str().unwrap_or_default().to_owned();
    let bot = |c: &Value| c["user"]["type"] == "app_user" || is_marked(&body(c));
    posted
        .iter()
        .filter(|c| c["parent"].is_null())
        .map(|c| {
            let replies: Vec<Value> = posted
                .iter()
                .filter(|r| !r["parent"].is_null() && root_of(all, &r["id"]) == c["id"])
                .map(|r| json!({"author": r["user"]["display_name"], "bot": bot(r), "body": body(r)}))
                .collect();
            let inline = &c["inline"];
            let line = if inline["to"].is_null() { &inline["from"] } else { &inline["to"] };
            let mut row = json!({"id": c["id"].as_f64().map(number_text),
                "author": c["user"]["display_name"], "bot": bot(c), "path": inline["path"],
                "line": line, "body": body(c), "at": c["created_on"],
                "resolved": !c["resolution"].is_null(), "replies": replies});
            if let Some(url) = c["links"]["html"]["href"].as_str().filter(|u| https_url(u)) {
                row["url"] = json!(url);
            }
            row
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pipelines_number_is_read_from_its_own_repositorys_link() {
        let of = |url| pipeline("kelp/cove", url);
        let both = [
            "https://bitbucket.org/kelp/cove/pipelines/results/31",
            "https://bitbucket.org/kelp/cove/addon/pipelines/home#!/results/31",
        ];
        assert!(both.iter().all(|url| of(url).as_deref() == Some("31")));
        assert_eq!(
            of("https://bitbucket.org/kelp/other/pipelines/results/31"),
            None
        );
        assert_eq!(of("https://ci.example.com/pipelines/results/31"), None);
    }
}
