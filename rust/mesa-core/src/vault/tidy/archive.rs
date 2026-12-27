//! `mesa vault archive` and `mesa vault restore`: the notes a person picked of `mesa vault tidy`'s moved
//! under `archive/`, or back. A note keeps its whole path there, so a wikilink to it still finds it
//! by the end of that path, in Mesa and in Obsidian.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::vault::save::{record_change, scope};
use crate::vault::tidy::{hash, scan};

/// One note's move, or one that an earlier run made and did not finish.
struct Move {
    from: String,
    to: String,
    /// Its lines of index.md.
    index: String,
    /// Why, as `mesa vault tidy` says it.
    why: Option<(&'static str, String)>,
    /// Still to be made.
    due: bool,
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    if let Err(code) = crate::vault::save::writable(call.json) {
        return Some(code);
    }
    Some(moved(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn moved(call: &Call) -> Result<ExitCode, Failure> {
    let away = call.name == "vault archive";
    crate::profile::context::person_only(if away {
        "Archiving a vault note"
    } else {
        "Restoring a vault note"
    })?;
    let config = crate::profile::config::opened(call)?;
    let vault = Path::new(config["vault"].as_str().unwrap_or_default());
    crate::vault::daily::log_failure(vault)?;
    if crate::receipts::write::accepts_mesa_writes(vault) != Some(true) {
        let message = format!("{} is not a vault; run mesa vault init", vault.display());
        return Err(Failure::new("invalid_config", message));
    }
    let mut given: Vec<&str> = Vec::new();
    let more = call.rest("more").iter().map(String::as_str);
    for note in std::iter::once(call.arg("note")).chain(more) {
        if !given.contains(&note) {
            given.push(note);
        }
    }
    let profile = crate::profile::context::current(call);
    crate::vault::lock::with_vault_lock(vault, || {
        // Every refusal comes before the first move.
        let moves = if away {
            to_archive(vault, &given)?
        } else {
            to_restore(vault, &given)?
        };
        carry(call, vault, &profile, moves, away)
    })?
}

/// Whether a plain file is at `path`, or the refusal of one out of the vault's scope.
fn there(vault: &Path, path: &str) -> Result<bool, Failure> {
    match scope(&vault.to_string_lossy(), path) {
        Some(Ok(there)) => Ok(there),
        Some(Err(why)) => Err(Failure::usage(format!("vault path {path} is {why}"))),
        None => Err(Failure::usage(format!(
            "vault path {path} is no plain file"
        ))),
    }
}

fn hash_of(vault: &Path, path: &str) -> Result<String, Failure> {
    std::fs::read(vault.join(path))
        .map(|bytes| hash(&bytes))
        .map_err(|_| Failure::internal(format!("{path} does not read")))
}

/// The moves of `given`, each `<path>@<hash>` as `mesa vault tidy` lists it: still a candidate, and
/// unchanged since.
fn to_archive(vault: &Path, given: &[&str]) -> Result<Vec<Move>, Failure> {
    let root = vault.to_string_lossy();
    let (listed, _) = scan(&root, None, false)?;
    let index = index_text(vault)?;
    let mut moves = Vec::new();
    for note in given {
        let Some((path, seen)) = note.rsplit_once('@') else {
            let message =
                format!("pass a note as mesa vault tidy lists it, <path>@<hash>, not {note}");
            return Err(Failure::usage(message));
        };
        let lines = lines_of(&index, path);
        if !there(vault, path)? {
            // Moved by a run that stopped, or by this same one before.
            let to = format!("archive/{path}");
            if !there(vault, &to)? || hash_of(vault, &to)? != seen {
                return Err(Failure::new("not_found", format!("no note at {path}")));
            }
            moves.push(Move {
                from: path.to_owned(),
                to,
                index: lines,
                why: None,
                due: false,
            });
            continue;
        }
        if hash_of(vault, path)? != seen {
            let message = format!("{path} changed since it was listed: look at it again");
            return Err(Failure::new("conflict", message));
        }
        let Some(candidate) = listed.iter().find(|c| c.path == path) else {
            let message = format!("{path} is not a note mesa vault tidy proposes");
            return Err(Failure::usage(message));
        };
        // An older note of this name may be there: a numbered folder keeps both, and their names.
        let mut to = format!("archive/{path}");
        let mut n = 2;
        while there(vault, &to)? {
            to = format!("archive/{n}/{path}");
            n += 1;
        }
        moves.push(Move {
            from: path.to_owned(),
            to,
            index: lines,
            why: Some((candidate.reason, candidate.keep.clone())),
            due: true,
        });
    }
    Ok(moves)
}

/// The moves of `given`, paths under `archive/`, back to where each note was.
fn to_restore(vault: &Path, given: &[&str]) -> Result<Vec<Move>, Failure> {
    let mut moves = Vec::new();
    for note in given {
        let from = crate::vault::tidy::supersede::note_path(note);
        let rest = from.strip_prefix("archive/").unwrap_or_default();
        let known = |path: &str| path.starts_with("wiki/") || path.starts_with("projects/");
        // One put away beside another of its name is a folder further in.
        let to = match rest.split_once('/') {
            Some((_, path)) if !known(rest) => path,
            _ => rest,
        };
        if !known(to) {
            let message =
                format!("pass a note under archive/wiki/ or archive/projects/, not {note}");
            return Err(Failure::usage(message));
        }
        let due = there(vault, &from)?;
        // Two put away under one name have one place to go back to.
        let taken = there(vault, to)? || moves.iter().any(|m: &Move| m.to == to);
        if due && taken {
            let message = format!("{to} is there already: rename it, then restore {from}");
            return Err(Failure::new("conflict", message));
        }
        let last = last(vault, &from);
        if !due && !(taken && last.is_some()) {
            return Err(Failure::new("not_found", format!("no note at {from}")));
        }
        let index = last.and_then(|(_, note)| Some(note.get("index")?.as_str()?.to_owned()));
        moves.push(Move {
            to: to.to_owned(),
            from,
            index: index.unwrap_or_default(),
            why: None,
            due,
        });
    }
    Ok(moves)
}

/// The newest receipt's word on the note archived at `path`: whether it was put there, and what it
/// kept of it.
fn last(vault: &Path, path: &str) -> Option<(bool, Value)> {
    let files = crate::receipts::store::files(vault)?;
    let receipts = files
        .iter()
        .filter_map(|file| crate::receipts::store::read(vault, file));
    receipts.into_iter().find_map(|r| {
        let of = |key: &str, end: &str| {
            let notes = r.outputs.get(key)?.as_array()?;
            notes.iter().find(|n| n[end] == path).cloned()
        };
        of("archived", "to")
            .map(|n| (true, n))
            .or_else(|| of("restored", "from").map(|n| (false, n)))
    })
}

/// index.md's text, empty without one.
fn index_text(vault: &Path) -> Result<String, Failure> {
    match std::fs::read_to_string(vault.join("index.md")) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(Failure::internal(format!("index.md does not read: {e}")))
        }
        text => Ok(text.unwrap_or_default()),
    }
}

/// The lines of `index` that are the note at `path`'s own.
fn lines_of(index: &str, path: &str) -> String {
    index
        .split_inclusive('\n')
        .filter(|line| is_own(line, path))
        .collect()
}

/// Whether an index line lists the note at `path`, as Mesa writes one.
fn is_own(line: &str, path: &str) -> bool {
    let link = line.strip_prefix("- [[").unwrap_or_default();
    let rest = link.strip_prefix(path.strip_suffix(".md").unwrap_or(path));
    rest.is_some_and(|r| r.starts_with("]]") || r.starts_with('|'))
}

/// Makes the moves, with their index lines and one receipt. Each step leaves what a run after it
/// needs: a move that fails stops the rest, and those made are kept and recorded.
fn carry(
    call: &Call,
    vault: &Path,
    profile: &str,
    moves: Vec<Move>,
    away: bool,
) -> Result<ExitCode, Failure> {
    let mut done = Vec::new();
    let mut failed = None;
    for m in moves {
        if m.due {
            let to = vault.join(&m.to);
            let made = std::fs::create_dir_all(to.parent().unwrap_or(vault)).and_then(|()| {
                // A rename would replace it.
                if to.symlink_metadata().is_ok() {
                    return Err(std::io::ErrorKind::AlreadyExists.into());
                }
                std::fs::rename(vault.join(&m.from), &to)
            });
            if let Err(e) = made {
                failed = Some(Failure::internal(format!("{} was not moved: {e}", m.from)));
                break;
            }
        }
        done.push(m);
    }
    let (verb, key) = if away {
        ("Archived", "archived")
    } else {
        ("Restored", "restored")
    };
    let unwritten = |what: &str| Failure::internal(format!("{what} was not written; run it again"));
    let index = index_after(vault, &done, away)?;
    let archive_path = |m: &Move| if away { m.to.clone() } else { m.from.clone() };
    // What an earlier run finished is left out: its receipt keeps the index lines.
    let open: Vec<&Move> = done
        .iter()
        .filter(|m| {
            let recorded = || last(vault, &archive_path(m)).is_some_and(|(put, _)| put == away);
            m.due || !m.index.is_empty() || !recorded()
        })
        .collect();
    let settled = open.is_empty();
    let write_index = || match &index {
        Some(text) => {
            crate::shared::state::write_atomic(&vault.join("index.md"), text.as_bytes(), 0o666)
                .ok_or_else(|| unwritten("index.md"))
        }
        None => Ok(()),
    };
    let mut recorded = (Value::Null, None);
    if !settled {
        // The receipt holds the index lines, so they go only after it, and come back before it.
        if !away {
            write_index()?;
        }
        let notes: Vec<Value> = open.iter().map(|m| noted(m, away)).collect();
        let action = crate::receipts::write::Action {
            kind_type: "action",
            kind: "vault-change",
            summary: format!(
                "{verb} {}",
                crate::impact::report::counted(open.len(), "vault note")
            ),
            inputs: json!({}),
            outputs: json!({ key: notes }),
            ..Default::default()
        };
        let argv = crate::cli::dispatch::args();
        let now = crate::shared::state::now_ms();
        recorded = record_change(vault, profile, &argv, action, now)
            .ok_or_else(|| unwritten("the receipt"))?;
        if away {
            write_index()?;
        }
    }
    if let Some(failure) = failed {
        return Err(failure);
    }
    let shown: Vec<Value> = done
        .iter()
        .map(|m| json!({"from": m.from, "to": m.to}))
        .collect();
    let mut lines: Vec<String> = done
        .iter()
        .map(|m| format!("{} -> {}", m.from, m.to))
        .collect();
    lines.push(if settled {
        format!("{} already", verb.to_lowercase())
    } else if away {
        "undo with mesa vault restore <note>, the path on the right".into()
    } else {
        format!(
            "restored {}",
            crate::impact::report::counted(done.len(), "note")
        )
    });
    let data = json!({"changed": !settled, "notes": shown});
    Ok(crate::receipts::write::recorded(
        call.json,
        data,
        &lines.join("\n"),
        recorded,
    ))
}

/// What a receipt keeps of a move.
fn noted(m: &Move, away: bool) -> Value {
    let mut note = Map::new();
    note.insert("from".into(), json!(m.from));
    note.insert("to".into(), json!(m.to));
    if let Some((reason, keep)) = &m.why {
        note.insert("reason".into(), json!(reason));
        note.insert("keep".into(), json!(keep));
    }
    if away && !m.index.is_empty() {
        note.insert("index".into(), json!(m.index));
    }
    Value::Object(note)
}

/// index.md once the moves' lines are out of it, or back at its end; none when it stays as it is.
fn index_after(vault: &Path, done: &[Move], away: bool) -> Result<Option<String>, Failure> {
    if done.iter().all(|m| m.index.is_empty()) {
        return Ok(None);
    }
    let was = index_text(vault)?;
    let mut text = was.clone();
    for m in done {
        if away {
            text = text
                .split_inclusive('\n')
                .filter(|line| !is_own(line, &m.from))
                .collect();
        } else if !m.index.is_empty() && lines_of(&text, &m.to).is_empty() {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text += &m.index;
        }
    }
    Ok((text != was).then_some(text))
}
