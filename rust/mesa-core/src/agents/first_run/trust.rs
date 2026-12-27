//! Whether agents may run in the folders of the person's projects here with no question of their own. The
//! person answers once for all agents, in `~/.mesa/agents.json`, and only then does Mesa write a folder into
//! an agent's own list of trusted ones, as each session starts.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sessions::native::history::codex_home;
use crate::shared::state::{Change, change_json, read_object};

/// Trust the folders of the projects Mesa has here, or leave each to the agent's own question.
const ANSWERS: [&str; 2] = ["projects", "ask"];

fn file() -> PathBuf {
    Path::new(&crate::profile::context::home()).join(".mesa/agents.json")
}

/// What the person answered; none before they did.
pub fn answered() -> Option<String> {
    let said = read_object(&file()).get("trust")?.as_str()?.to_owned();
    ANSWERS.contains(&said.as_str()).then_some(said)
}

/// `mesa agents trust <projects|ask>`.
pub fn answer(call: &Call) -> ExitCode {
    let given = call.arg("answer");
    let kept = crate::profile::context::person_only("Trusting folders").and_then(|()| {
        if !ANSWERS.contains(&given) {
            let known = ANSWERS.join(" or ");
            return Err(Failure::usage(format!("no answer {given}: {known}")));
        }
        set(&file(), |all| {
            all.insert("trust".into(), json!(given));
        })
        .ok_or_else(|| Failure::internal("the answer could not be kept: try again"))
    });
    if let Err(failure) = kept {
        return failure.answer(call.json);
    }
    noted("claude");
    let text = match given {
        "projects" => "Agents run in your projects' folders here, and do not ask first.",
        _ => "Each agent asks about a folder it has not seen, in its session.",
    };
    say_data(call.json, &json!({"trust": given}), text)
}

/// Changes the object in `file`, or in the one it links to; one that does not read is left as it is.
pub(super) fn set(file: &Path, change: impl FnOnce(&mut Map<String, Value>)) -> Option<()> {
    let real = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_owned());
    let done = change_json::<(), ()>(&real, |now| {
        let mut all = match now {
            None => Map::new(),
            Some(Value::Object(all)) => all.clone(),
            Some(_) => return Change::Fail(()),
        };
        change(&mut all);
        Change::Next(Value::Object(all), ())
    });
    done?.ok()
}

/// Claude Code's own file, and the folder of its settings.
pub(crate) fn claude() -> (PathBuf, PathBuf) {
    let home = PathBuf::from(crate::profile::context::home());
    match std::env::var_os("CLAUDE_CONFIG_DIR").filter(|dir| !dir.is_empty()) {
        Some(dir) => (Path::new(&dir).join(".claude.json"), dir.into()),
        None => (home.join(".claude.json"), home.join(".claude")),
    }
}

/// Claude Code's start pages, once the person read its notes in Mesa's question and it is signed in: a
/// colour theme, which is a taste, and those same notes.
pub fn noted(agent: &str) {
    if agent != "claude" || answered().is_none() {
        return;
    }
    let (own, settings) = claude();
    let done = read_object(&own).get("hasCompletedOnboarding") == Some(&json!(true));
    if done || crate::agents::sign_in::accounts::signed_in(agent) != Some(true) {
        return;
    }
    let settings = settings.join("settings.json");
    let done = set(&settings, |all| {
        all.entry("theme").or_insert(json!("auto"));
    })
    .and_then(|()| {
        set(&own, |all| {
            all.insert("hasCompletedOnboarding".into(), json!(true));
        })
    });
    // Its own pages then show in the session, which says that it waits for the person.
    let _ = done;
}

/// Before a session of `agent` starts in `cwd`, for the project in `project`. A conversation that was adopted may
/// run anywhere: only a folder in the project, or in Mesa's own `worktrees`, is what the person said yes to.
pub fn before_start(agent: &str, project: &str, cwd: &str, worktrees: &Path) {
    // One who signed in by hand, after the answer.
    noted(agent);
    if answered().as_deref() != Some("projects") {
        return;
    }
    let real = |folder: &Path| std::fs::canonicalize(folder).ok();
    let Some(project) = real(Path::new(project)) else {
        return;
    };
    let _ = folder_of(agent, &project);
    let own = |cwd: &PathBuf| {
        cwd.starts_with(&project) || real(worktrees).is_some_and(|all| cwd.starts_with(all))
    };
    if let Some(cwd) = real(Path::new(cwd)).filter(own) {
        let _ = folder_of(agent, &cwd);
    }
}

/// `folder` as one `agent` trusts, in its own words. None when its file does not take it: it then asks.
pub(super) fn folder_of(agent: &str, folder: &Path) -> Option<()> {
    let folder = std::fs::canonicalize(folder).ok()?;
    let folder = folder.to_str()?;
    let home = PathBuf::from(crate::profile::context::home());
    match agent {
        "claude" => {
            let (own, _) = claude();
            let has = Value::Object(read_object(&own));
            if has["projects"][folder]["hasTrustDialogAccepted"] == true {
                return Some(());
            }
            let mut fits = false;
            set(&own, |all| {
                let projects = all.entry("projects").or_insert_with(|| json!({}));
                if let Some(projects) = projects.as_object_mut()
                    && let Some(one) = projects
                        .entry(folder)
                        .or_insert_with(|| json!({}))
                        .as_object_mut()
                {
                    one.insert("hasTrustDialogAccepted".into(), json!(true));
                    fits = true;
                }
            })?;
            fits.then_some(())
        }
        "codex" => {
            let file = codex_home(home.to_str()?).join("config.toml");
            std::fs::create_dir_all(file.parent()?).ok()?;
            let file = std::fs::canonicalize(&file).unwrap_or(file);
            // Two sessions that start at once each add their folder.
            crate::shared::state::locked(&file, || {
                let text = match std::fs::read_to_string(&file) {
                    Ok(text) => text,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                    Err(_) => return None,
                };
                let next = codex_trusts(&text, folder)?;
                if next == text {
                    return Some(());
                }
                crate::shared::state::write_atomic(&file, next.as_bytes(), 0o600)
            })?
        }
        "antigravity" => {
            let file = crate::agents::antigravity::settings_path(&home);
            let has = |all: &Map<String, Value>| {
                let list = all.get("trustedWorkspaces").and_then(Value::as_array);
                list.is_some_and(|list| list.iter().any(|one| one == folder))
            };
            if has(&read_object(&file)) {
                return Some(());
            }
            let mut fits = false;
            set(&file, |all| {
                let list = all.entry("trustedWorkspaces").or_insert_with(|| json!([]));
                if let Some(list) = list.as_array_mut() {
                    list.push(json!(folder));
                    fits = true;
                }
            })?;
            fits.then_some(())
        }
        _ => None,
    }
}

/// Codex's config with `folder` trusted, the rest of it as it was; one that says something of the folder
/// already is not changed. None when it does not read, before or after.
fn codex_trusts(text: &str, folder: &str) -> Option<String> {
    use crate::shared::formats::toml::parse;
    if !parse(text)?["projects"][folder].is_null() {
        return Some(text.to_owned());
    }
    let gap = if text.is_empty() || text.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let key = serde_json::to_string(folder).ok()?;
    let next = format!("{text}{gap}\n[projects.{key}]\ntrust_level = \"trusted\"\n");
    let trusted = parse(&next)?["projects"][folder]["trust_level"] == "trusted";
    trusted.then_some(next)
}

#[cfg(test)]
mod tests {
    use super::codex_trusts;

    #[test]
    fn codexs_config_keeps_what_it_has() {
        let own = "model = \"o3\" # pick";
        let next = codex_trusts(own, "/src/tide pool").unwrap();
        assert!(next.starts_with(own));
        assert_eq!(codex_trusts(&next, "/src/tide pool").unwrap(), next);
        let refused = "[projects.\"/src/tide\"]\ntrust_level = \"untrusted\"\n";
        assert_eq!(codex_trusts(refused, "/src/tide").unwrap(), refused);
        assert!(codex_trusts("a = 1\na = 2\n", "/src/tide").is_none());
    }
}
