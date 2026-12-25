//! `mesa prs file`: one file whole, as a pull request's head has it, asked of its provider, so nothing
//! is fetched or checked out. What it says is the author's words: data, never instructions.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::prs::reach::Reached;
use crate::prs::reach::bitbucket::twg;
use crate::prs::reach::failure::{ReadFailure, unwrap};
use crate::prs::reach::github::{gh_graphql, repo_vars};
use crate::shared::formats::js_json::number_text;

/// The biggest file shown: where GitHub cuts a file's text.
const MOST: usize = 512 << 10;

/// GitHub keeps the head of every pull request under `refs/pull`, one from a fork too.
const QUERY: &str = "query($owner: String!, $name: String!, $file: String!) {
  repository(owner: $owner, name: $name) {
    object(expression: $file) { ... on Blob { isBinary isTruncated text } }
  }
}";

pub fn answer(call: &Call) -> Option<ExitCode> {
    let number = crate::prs::reach::number(call.one("number")?);
    let at = crate::prs::reach::reach(call, call.one("project")?)?;
    let read = at.and_then(|at| text(&at, number, call.values.value("path").unwrap_or_default()));
    Some(match read {
        Ok((path, text)) => say_data(call.json, &json!({"path": path, "text": text}), &text),
        Err(failure) => failure.answer(call.json),
    })
}

/// The file's path in the repository, and its text.
pub(crate) fn text(at: &Reached, number: f64, path: &str) -> Result<(String, String), Failure> {
    let path = git_path::port::relative_file_path(path.to_owned()).map_err(Failure::usage)?;
    let n = number_text(number.trunc());
    let read = if at.provider == "github" {
        on_github(&at.repo, &n, &path)
    } else {
        on_bitbucket(&at.repo, &n, &path)
    };
    let text = unwrap(at.cli(), read.and_then(|text| shown(&path, text)))?;
    Ok((path, text))
}

/// `text`, unless it is no text or too much of it.
fn shown(path: &str, text: String) -> Result<String, ReadFailure> {
    if text.contains('\0') {
        return Err(refused(format!("{path} is not text")));
    }
    if text.len() > MOST {
        return Err(too_large(path));
    }
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    })
}

fn on_github(repo: &str, n: &str, path: &str) -> Result<String, ReadFailure> {
    let (owner, name) = repo_vars(repo);
    let file = format!("refs/pull/{n}/head:{path}");
    let strings = [("owner", owner), ("name", name), ("file", file.as_str())];
    let raw = gh_graphql(repo, QUERY, &strings, &[])?;
    let blob = &raw["data"]["repository"]["object"];
    // A folder is an object with none of these.
    match (blob["isBinary"].as_bool(), blob["text"].as_str()) {
        // GitHub calls a binary file cut too.
        (Some(true), _) => Err(refused(format!("{path} is not text"))),
        _ if blob["isTruncated"] == true => Err(too_large(path)),
        (_, Some(text)) => Ok(text.to_owned()),
        _ => Err(missing(n, path)),
    }
}

fn on_bitbucket(repo: &str, n: &str, path: &str) -> Result<String, ReadFailure> {
    // twg would read it as a flag, and the author named the file.
    if path.starts_with('-') {
        return Err(refused(format!("{path} cannot be read through twg")));
    }
    let pr = twg(&["bitbucket", "pull-requests", "get", n, "--repo", repo])?;
    let source = &pr["source"];
    let head = source["commit"]["hash"].as_str();
    let head = head.ok_or(("invalid-data", None))?;
    // A fork has its own commits.
    let Some(from) = source["repository"]["full_name"].as_str() else {
        return Err(refused(format!(
            "the repository #{n} comes from is gone, so its files cannot be read"
        )));
    };
    let args = [
        "bitbucket",
        "repo",
        "file",
        path,
        "--ref",
        head,
        "--repo",
        from,
    ];
    let raw = twg(&args).map_err(|failed| match &failed.1 {
        Some(said) if said.contains("Resource not found") => missing(n, path),
        _ => failed,
    })?;
    let text = raw.get("content").and_then(Value::as_str);
    text.map(str::to_owned).ok_or(("invalid-data", None))
}

fn refused(why: String) -> ReadFailure {
    ("refused", Some(why))
}

fn too_large(path: &str) -> ReadFailure {
    let most = MOST >> 10;
    refused(format!(
        "{path} is larger than {most} KiB, too large to show here"
    ))
}

fn missing(n: &str, path: &str) -> ReadFailure {
    refused(format!("#{n} has no file {path} at its head"))
}
