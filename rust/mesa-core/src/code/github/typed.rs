//! `gh` as a person or an agent types it on a machine with more than one GitHub account: Mesa's own `gh` stands
//! before the real one, and runs it with the token of the account that the folder's repository uses, in the
//! environment of that one program. gh's active account stays as it is, and no token is written anywhere.

use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use super::choice;
use crate::code::hosts::by_id;
use crate::code::notes::Notes;
use crate::code::projects::repo_at;
use crate::shared::process::shell_word;

/// Mesa's own folder for all it sets for the hosts.
fn ours() -> PathBuf {
    Path::new(&crate::profile::context::home()).join(".mesa/git")
}

/// The folder of the `gh` that knows the accounts.
pub fn folder() -> PathBuf {
    ours().join("bin")
}

/// Where the real one goes when Mesa installs it: beside it there is room for Mesa's own on the PATH.
pub fn program() -> PathBuf {
    ours().join("programs/gh")
}

/// How Mesa's own `gh` ends.
const TYPED: &str = " code gh -- \"$@\"\n";

/// Whether `file` is Mesa's own `gh`, told by what it says: a script may run it with another HOME.
fn is_ours(file: &Path) -> bool {
    // The real one is many megabytes.
    std::fs::metadata(file).is_ok_and(|meta| meta.len() < 8192)
        && std::fs::read(file).is_ok_and(|text| text.ends_with(TYPED.as_bytes()))
}

/// The gh of its maker, wherever Mesa's stands on the PATH.
pub fn real() -> Option<PathBuf> {
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let runs = |one: &PathBuf| {
        std::fs::metadata(one)
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    };
    let all: Vec<PathBuf> = std::env::split_paths(&paths)
        .map(|dir| dir.join("gh"))
        .filter(runs)
        .collect();
    let (its, others): (Vec<PathBuf>, Vec<PathBuf>) = all.into_iter().partition(|one| is_ours(one));
    // The one Mesa installed is beside its own, whatever HOME says.
    let beside = its.iter().filter_map(|one| {
        let own = std::fs::canonicalize(one).ok()?;
        Some(own.parent()?.parent()?.join("programs/gh"))
    });
    let mut all = others.into_iter().chain(beside).chain([program()]);
    all.find(runs)
}

/// Puts Mesa's `gh` first on the PATH where there are `several` accounts, and the real one back where not. A
/// `gh` in ~/.local/bin that is not Mesa's link is never touched.
pub fn place(several: bool) -> Option<()> {
    let own = folder().join("gh");
    if several {
        let mesa = crate::shared::self_path::exe()?;
        let text = format!("#!/bin/sh\nexec {}{TYPED}", shell_word(mesa.to_str()?));
        if std::fs::read_to_string(&own).ok().as_ref() != Some(&text) {
            std::fs::create_dir_all(folder()).ok()?;
            crate::shared::state::write_atomic(&own, text.as_bytes(), 0o755)?;
        }
    }
    let to = if several { own.clone() } else { program() };
    let link = Path::new(&crate::profile::context::home()).join(".local/bin/gh");
    let now = std::fs::read_link(&link).ok();
    let free = match &now {
        Some(now) => now.starts_with(ours()),
        None => std::fs::symlink_metadata(&link).is_err(),
    };
    if free && now.as_ref() != Some(&to) {
        if to.exists() {
            std::fs::create_dir_all(link.parent()?).ok()?;
            let new = link.with_file_name(format!(".mesa-gh-{}", std::process::id()));
            symlink(&to, &new).ok()?;
            std::fs::rename(&new, &link).ok()?;
        } else if now.is_some() {
            std::fs::remove_file(&link).ok()?;
        }
    }
    if !several {
        let _ = std::fs::remove_file(&own);
    }
    Some(())
}

/// The repository that `args` name with `--repo`: none said, one at GitHub, or one elsewhere.
fn named(args: &[String]) -> Option<Option<String>> {
    let mut words = args.iter().take_while(|word| *word != "--");
    while let Some(word) = words.next() {
        let given = match word.as_str() {
            "-R" | "--repo" => words.next().map(String::as_str),
            word => word
                .strip_prefix("--repo=")
                .or_else(|| word.strip_prefix("-R").filter(|_| !word.starts_with("--"))),
        };
        if let Some(given) = given {
            return Some(at_github(given));
        }
    }
    None
}

/// `[host/]owner/name` or an address, when it is GitHub's.
fn at_github(given: &str) -> Option<String> {
    let path = given.strip_prefix("https://").unwrap_or(given);
    let path = match path.split('/').count() {
        2 if path == given => path,
        _ => path.strip_prefix("github.com/")?,
    };
    choice::repository(path)
}

/// The token gh gets here for `args`; none where it runs as it is.
fn token(args: &[String]) -> Result<Option<String>, String> {
    let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let own = [
        "auth",
        "config",
        "completion",
        "help",
        "version",
        "--version",
        "--help",
    ];
    let as_it_is = args.first().is_none_or(|word| own.contains(&word.as_str()))
        || set("GH_TOKEN").or(set("GITHUB_TOKEN")).is_some()
        || set("GH_HOST").is_some_and(|host| host != "github.com");
    let host = by_id("github").filter(|_| !as_it_is);
    let Some(host) = host.filter(|host| Notes::of(host).several()) else {
        return Ok(None);
    };
    let signed = |repo: &str| choice::signed(host, repo, None);
    let asked = named(args).or_else(|| set("GH_REPO").map(|repo| at_github(&repo)));
    let signed = match asked {
        // Another's repository may be one that no account was chosen for.
        Some(repo) => repo.and_then(|repo| signed(&repo).ok()).flatten(),
        None => {
            let cwd = std::env::current_dir().ok();
            let repo = cwd.and_then(|cwd| repo_at(cwd.to_str()?));
            match repo.as_deref().map(signed) {
                // Its active account cannot read it either, and much of gh is not about this folder.
                Some(Err(why))
                    if repo
                        .as_deref()
                        .is_some_and(|repo| why == choice::Stuck::Nobody.words(repo)) =>
                {
                    eprintln!("mesa: {why}: gh runs as its active one");
                    None
                }
                signed => signed.transpose()?.flatten(),
            }
        }
    };
    Ok(signed.map(|(_, token)| token))
}

/// `mesa code gh -- <words>`: gh in this process's place.
pub fn run(args: &[String]) -> ExitCode {
    let Some(gh) = real() else {
        eprintln!("mesa: gh is not installed here");
        return ExitCode::from(127);
    };
    let token = match token(args) {
        Ok(token) => token,
        Err(why) => {
            eprintln!("mesa: {why}");
            return ExitCode::FAILURE;
        }
    };
    let mut command = Command::new(gh);
    command.args(args);
    if let Some(token) = token {
        command.env("GH_TOKEN", token);
    }
    let failed = command.exec();
    eprintln!("mesa: gh did not start: {failed}");
    ExitCode::from(126)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_repository_a_call_names_is_read_as_gh_reads_it() {
        let of = |line: &str| {
            let words: Vec<String> = line.split(' ').map(str::to_owned).collect();
            named(&words)
        };
        let cove = Some(Some("tide/cove".to_owned()));
        for line in [
            "pr list -R tide/cove",
            "pr list -Rtide/cove",
            "pr --repo=tide/cove list",
            "issue list --repo github.com/tide/cove",
            "issue list --repo https://github.com/tide/cove",
        ] {
            assert_eq!(of(line), cove, "{line}");
        }
        assert_eq!(of("pr list -R git.example.com/tide/cove"), Some(None));
        assert_eq!(of("pr list"), None);
        assert_eq!(of("api x -- -R tide/cove"), None);
    }
}
