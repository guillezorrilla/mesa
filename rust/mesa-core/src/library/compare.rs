//! What a change does to a Company library's files, each whole text with what is taken out and put in, for
//! a person to agree to: a character that shows as nothing is written out, and a comparison that does
//! not add up to both texts is no answer.

use serde_json::{Value, json};

use crate::library::repo::{Entry, Repo};

/// Each file that differs between the trees of `before` and `after`.
pub fn shown(repo: &Repo, before: &[Entry], after: &[Entry]) -> Result<Vec<Value>, String> {
    let find = |all: &[Entry], path: &str| all.iter().find(|e| e.path == path).cloned();
    let paths = crate::library::check::differing(before, after);
    let one = |path: &String| file(repo, path, &find(before, path), &find(after, path));
    paths.iter().map(one).collect()
}

/// The id of exactly this difference, by which a person says what they read.
pub fn id(repo: &Repo, before: &[Entry], after: &[Entry]) -> Option<String> {
    let side = |side: &str, all: &[Entry]| -> Vec<Entry> {
        let moved = all.iter().cloned().map(|mut e| {
            e.path = format!("{side}/{}", e.path);
            e
        });
        moved.collect()
    };
    repo.tree_of(&[side("out", before), side("put", after)].concat())
}

fn file(
    repo: &Repo,
    path: &str,
    before: &Option<Entry>,
    after: &Option<Entry>,
) -> Result<Value, String> {
    let unread = || format!("{path} could not be compared");
    let bytes = |entry: &Option<Entry>| -> Result<Vec<u8>, String> {
        let Some(entry) = entry else {
            return Ok(Vec::new());
        };
        let files = repo.files(std::slice::from_ref(entry)).ok_or_else(unread)?;
        Ok(files.into_iter().next().ok_or_else(unread)?.bytes)
    };
    let (old, new) = (bytes(before)?, bytes(after)?);
    let kind = match (before, after) {
        (None, _) => "new",
        (_, None) => "gone",
        _ => "changed",
    };
    let runs = |entry: &Option<Entry>| entry.as_ref().is_some_and(|e| e.mode == "100755");
    let mut shown =
        json!({"path": path, "kind": kind, "program": runs(after), "wasProgram": runs(before)});
    let text = |bytes: &[u8]| {
        let text = std::str::from_utf8(bytes).ok()?;
        (!text.contains('\0')).then(|| text.to_owned())
    };
    let (Some(old_text), Some(new_text)) = (text(&old), text(&new)) else {
        shown["bytes"] = json!(new.len());
        return Ok(shown);
    };
    shown["rows"] = json!(rows(repo, (before, &old_text), (after, &new_text)).ok_or_else(unread)?);
    Ok(shown)
}

/// The lines of both texts in one: kept, taken out, put in.
fn rows(
    repo: &Repo,
    (before, old): (&Option<Entry>, &str),
    (after, new): (&Option<Entry>, &str),
) -> Option<Vec<Value>> {
    let line = |kind: &str, text: &str| {
        let seen = crate::shared::untrusted::seen(text);
        json!({"kind": kind, "hidden": seen != text, "text": seen})
    };
    let all = |kind: &str, text: &str| text.split_terminator('\n').map(|l| line(kind, l)).collect();
    let (Some(before), Some(after)) = (before, after) else {
        return Some(if before.is_none() {
            all("add", new)
        } else {
            all("del", old)
        });
    };
    if before.blob == after.blob {
        return Some(all("context", new));
    }
    let args = [
        "-c",
        "diff.suppressBlankEmpty=false",
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--text",
        "--unified=1000000",
        &before.blob,
        &after.blob,
    ];
    let patch = repo.text(&args)?;
    let read = crate::git::command::patch_lines(&patch)?;
    let read: Vec<(&str, &str)> = read
        .iter()
        .filter_map(|row| Some((row["kind"].as_str()?, row["text"].as_str()?)))
        .filter(|(kind, _)| ["add", "del", "context"].contains(kind))
        .collect();
    let without = |kind: &str| -> Vec<&str> {
        let rows = read.iter().filter(|(k, _)| *k != kind);
        rows.map(|(_, text)| *text).collect()
    };
    let whole = |text: &str, rows: Vec<&str>| text.split_terminator('\n').eq(rows);
    if !whole(old, without("add")) || !whole(new, without("del")) {
        return None;
    }
    let mut rows: Vec<Value> = read.iter().map(|(kind, text)| line(kind, text)).collect();
    if old.ends_with('\n') != new.ends_with('\n') {
        let what = if new.ends_with('\n') {
            "now"
        } else {
            "no longer"
        };
        rows.push(json!({"kind": "note", "hidden": false, "text": format!("the last line {what} ends with a line break")}));
    }
    Some(rows)
}

/// The same as a terminal shows it.
pub fn words(files: &[Value]) -> String {
    let mut lines = Vec::new();
    for file in files {
        let path = file["path"].as_str().unwrap_or_default();
        let kind = file["kind"].as_str().unwrap_or_default();
        lines.push(format!("{path} ({kind})"));
        if file["program"] != file["wasProgram"] {
            let now = if file["program"] == true {
                "is"
            } else {
                "is not"
            };
            lines.push(format!("  ! it {now} a program that can be run now"));
        }
        if let Some(bytes) = file["bytes"].as_u64() {
            lines.push(format!(
                "  ! it is not text, and cannot be shown: {bytes} bytes"
            ));
        }
        for row in file["rows"].as_array().into_iter().flatten() {
            let mark = match row["kind"].as_str() {
                Some("add") => "+",
                Some("del") => "-",
                Some("note") => "!",
                _ => " ",
            };
            let text = row["text"].as_str().unwrap_or_default();
            lines.push(format!("  {mark} {text}"));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::content::File;

    #[test]
    fn the_whole_text_is_shown_with_what_hides_in_it() {
        let dir = std::env::temp_dir().join(crate::shared::state::uuid().unwrap());
        let repo = Repo::open(&dir).unwrap();
        let entries = |path: &str, bytes: &[u8]| {
            let file = File {
                path: path.into(),
                executable: false,
                bytes: bytes.to_vec(),
            };
            repo.entries(&[file]).unwrap()
        };
        let before = entries("a.md", b"One\n\nTwo\n");
        let after = entries("a.md", "One\n\nT\u{200b}wo\u{e0041}".as_bytes());
        let found = shown(&repo, &before, &after).unwrap();
        let rows: Vec<&str> = found[0]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["text"].as_str().unwrap())
            .collect();
        let note = "the last line no longer ends with a line break";
        assert_eq!(rows, ["One", "", "Two", "T<U+200B>wo<U+E0041>", note]);
        assert_eq!(found[0]["rows"][3]["hidden"], true);
        let odd = shown(&repo, &before, &entries("a.md", b"One\0")).unwrap();
        assert_eq!(
            (&odd[0]["bytes"], &odd[0]["rows"]),
            (&json!(4), &Value::Null)
        );
        assert_eq!(shown(&repo, &before, &before).unwrap().len(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
