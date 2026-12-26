//! A bot's reports: the vault notes its weekly report and monthly review are saved as, under
//! `bots/<name>/reports/`, through `mesa vault save note`.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::note::dashboard;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

/// The folder of the bot `name` in the vault, beside its note.
pub(crate) fn folder(name: &str) -> String {
    format!("bots/{name}")
}

/// Where the `kind` report of the bot `name` for `day` is saved.
pub(crate) fn path(name: &str, kind: &str, day: &str) -> String {
    format!("{}/reports/{day}-{kind}.md", folder(name))
}

/// The bot whose report or dashboard the vault path `path` is, if it is one.
pub(crate) fn bot_of(path: &str) -> Option<&str> {
    match path.split('/').collect::<Vec<_>>()[..] {
        ["bots", name, "reports", _] if store::is_name(name) => Some(name),
        ["bots", name, dashboard::FILE] if store::is_name(name) => Some(name),
        _ => None,
    }
}

/// `mesa bots reports`: the bot's reports, newest first.
pub(crate) fn reports(call: &Call) -> Result<ExitCode, Failure> {
    let config = crate::profile::config::opened(call)?;
    let bot = store::get(call, call.arg("name"))?;
    let name = bot["name"].as_str().unwrap_or_default();
    let vault = Path::new(config["vault"].as_str().unwrap_or_default());
    let dir = format!("{}/reports", folder(name));
    let files = match std::fs::read_dir(vault.join(&dir)) {
        Ok(files) => files.flatten().collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(Failure::internal(format!("{dir} does not read: {e}"))),
    };
    let mut found: Vec<Value> = files
        .iter()
        .filter_map(|file| {
            let path = format!("{dir}/{}", file.file_name().to_str()?);
            path.ends_with(".md").then(|| report(vault, path))
        })
        .collect();
    let at = |r: &Value| (r["created"].to_string(), r["path"].to_string());
    found.sort_by_key(|r| std::cmp::Reverse(at(r)));
    let lines: Vec<String> = found
        .iter()
        .map(|r| {
            let text = |key: &str| r[key].as_str().unwrap_or_default();
            format!("{}  {}", text("path"), text("title"))
        })
        .collect();
    let text = if lines.is_empty() {
        format!("{name} has no reports yet")
    } else {
        lines.join("\n")
    };
    Ok(say_data(call.json, &json!(found), &text))
}

/// The report at `path`: its title and when it was saved, as far as its note reads.
fn report(vault: &Path, path: String) -> Value {
    let note = crate::vault::save::existing(vault, &path).flatten();
    let (fields, body) = note.unwrap_or_default();
    let title = body.lines().find_map(|line| line.strip_prefix("# "));
    json!({"path": path, "title": title, "created": fields.get("created")})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_is_a_note_in_its_bots_folder() {
        assert_eq!(
            bot_of(&path("scout", "weekly", "2026-01-02")),
            Some("scout")
        );
        assert_eq!(bot_of("bots/scout/dashboard.md"), Some("scout"));
        for other in [
            "bots/scout.md",
            "bots/scout/x.md",
            "bots/scout/dashboard-kept.md",
            "bots/scout/reports/a/b.md",
            "wiki/x.md",
        ] {
            assert_eq!(bot_of(other), None, "{other}");
        }
    }
}
