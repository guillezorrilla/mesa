//! `mesa files search`: the text of a checkout's files, by `git grep`: every file git knows or would
//! add, whatever its size, binaries left out.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};
use crate::shared::process::Lines;

mod line;
mod scope;

/// Lines an answer holds; the rest are counted.
const MAX_HITS: usize = 2_000;
const SECONDS: u64 = 30;

pub fn search(call: &Call, checkout: &Value, root: &str) -> Result<ExitCode, Failure> {
    let query = call.arg("query");
    if query.trim().is_empty() {
        return Ok(usage_error(call.json, "search query is required"));
    }
    if query.contains('\n') {
        return Ok(usage_error(call.json, "a search is one line"));
    }
    let scope = scope::pathspecs(root, call.values.value("in"), call.values.value("not"));
    let args = arguments(call, root, query, &scope);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let turn = call
        .values
        .value("latest")
        .map(|name| Turn::take(call, name));
    let mut found = Found::default();
    let ended = crate::shared::process::run_lines(
        "git",
        &args,
        SECONDS,
        &|| turn.as_ref().is_some_and(Turn::passed),
        &mut |line| found.add(line),
    )
    .map_err(|e| Failure::internal(format!("git did not start: {e}")))?;
    match ended {
        // 1 is git's word for nothing found.
        Lines::Ended(Some(0 | 1), _) => {}
        Lines::Ended(_, said) => return Err(refused(&said)),
        Lines::Stopped => return Err(Failure::new("locked", "a newer search took over")),
        Lines::TimedOut => {
            let message =
                format!("the search took over {SECONDS} seconds: name a folder to search");
            return Err(Failure::usage(message));
        }
    }
    let cut = found.total - found.total.min(MAX_HITS);
    let text = found.text(cut);
    let data = json!({
        "checkout": checkout,
        "query": query,
        "files": found.files,
        "total": found.total,
        "cut": cut,
    });
    Ok(say_data(call.json, &data, &text))
}

fn arguments(call: &Call, root: &str, query: &str, scope: &[String]) -> Vec<String> {
    let mut args: Vec<String> = vec!["-C".into(), root.into()];
    // Only the matches have a colour, so its marks say where each one is.
    for part in ["filename", "lineNumber", "column", "separator", "selected"] {
        args.extend(["-c".into(), format!("color.grep.{part}=normal")]);
    }
    args.extend(["-c".into(), format!("color.grep.match={}", line::COLOUR)]);
    // Git refuses `--untracked` to a person whose config searches submodules too.
    let words =
        "grep --untracked --no-recurse-submodules --line-number --column --null -I --color=always";
    args.extend(words.split(' ').map(str::to_owned));
    let given = |flag: &str| call.values.given(flag);
    args.push(if given("regex") { "-E" } else { "-F" }.into());
    if !given("case") {
        args.push("--ignore-case".into());
    }
    if given("word") {
        args.push("--word-regexp".into());
    }
    // After `-e` and `--`, neither a query nor a path is ever an option.
    args.extend(["-e".into(), query.into(), "--".into()]);
    args.extend(scope.iter().cloned());
    args
}

/// Git's reason, without the option it names.
fn refused(said: &str) -> Failure {
    let said = said.trim();
    let why = said.strip_prefix("fatal: ").unwrap_or(said);
    match why.strip_prefix("-e option, ") {
        Some(why) => {
            let why = why.rsplit_once("': ").map_or(why, |(_, why)| why);
            Failure::usage(format!("invalid regular expression: {why}"))
        }
        None => Failure::usage(format!("cannot search: {why}")),
    }
}

/// The hits by file, in git's order.
#[derive(Default)]
struct Found {
    files: Vec<Value>,
    total: usize,
}

impl Found {
    fn add(&mut self, line: &[u8]) {
        if self.total >= MAX_HITS {
            // Only counted: the rest of a common word's lines are many.
            self.total += usize::from(line::is_hit(line));
            return;
        }
        // A path that holds a line break comes in two: neither half is a hit.
        let Some((path, hit)) = line::read(line) else {
            return;
        };
        self.total += 1;
        match self.files.last_mut() {
            Some(file) if file["path"] == *path => {
                if let Some(hits) = file["hits"].as_array_mut() {
                    hits.push(hit);
                }
            }
            _ => self.files.push(json!({"path": path, "hits": [hit]})),
        }
    }

    fn text(&self, cut: usize) -> String {
        let mut lines = Vec::new();
        for file in &self.files {
            let path = file["path"].as_str().unwrap_or_default();
            for hit in file["hits"].as_array().into_iter().flatten() {
                let text = hit["text"].as_str().unwrap_or_default().trim_start();
                lines.push(format!("{path}:{}:{}: {text}", hit["line"], hit["column"]));
            }
        }
        if cut > 0 {
            lines.push(format!("{cut} more not shown"));
        }
        match lines.is_empty() {
            true => "no matches".to_owned(),
            false => lines.join("\n"),
        }
    }
}

/// The searches under one name take turns: starting one ends the one before it.
struct Turn {
    file: std::path::PathBuf,
    own: String,
}

impl Turn {
    fn take(call: &Call, name: &str) -> Turn {
        let kept = super::kept(call);
        let hash = crate::shared::hash::sha256(name.as_bytes());
        let file = kept.join(format!("{}.search", &hash[..16]));
        let own = format!("{} {}", std::process::id(), crate::shared::state::now_ms());
        let _ = std::fs::create_dir_all(&kept);
        let _ = crate::shared::state::write_atomic(Path::new(&file), own.as_bytes(), 0o600);
        Turn { file, own }
    }

    fn passed(&self) -> bool {
        std::fs::read_to_string(&self.file).is_ok_and(|now| now != self.own)
    }
}
