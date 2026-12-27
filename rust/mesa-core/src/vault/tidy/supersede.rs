//! A decision that replaces an earlier one (`mesa vault save decision --supersedes`, or a capture's
//! `supersedes`): each note links the other in its frontmatter, and only the newer is current.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;
use crate::vault::save::{existing, refuse_foreign, scope, write_note};

type Fields = Map<String, Value>;

/// In the newer note: links to those it replaces.
const SUPERSEDES: &str = "supersedes";
/// In the older note: the link to the one that replaced it.
const SUPERSEDED_BY: &str = "superseded_by";

/// `given` as the path of a note, which may leave out its `.md`.
pub(crate) fn note_path(given: &str) -> String {
    format!("{}.md", given.strip_suffix(".md").unwrap_or(given))
}

fn link(path: &str) -> Value {
    json!(format!("[[{}]]", path.strip_suffix(".md").unwrap_or(path)))
}

/// The path of the decision that replaced the one with `fields`, in `archive/` when it was put away
/// since; none once that note is gone, as nothing says what it said.
pub(crate) fn replaced_by(vault: &str, fields: &Value) -> Option<String> {
    if fields.get("type") != Some(&json!("decision")) {
        return None;
    }
    let link = fields.get(SUPERSEDED_BY)?.as_str()?;
    let target = link.strip_prefix("[[")?.strip_suffix("]]")?;
    let path = note_path(target.split(['|', '#']).next()?);
    [path.clone(), format!("archive/{path}")]
        .into_iter()
        .find(|path| scope(vault, path) == Some(Ok(true)))
}

/// An earlier decision whose note does not say yet that it was replaced.
pub(crate) struct Older {
    path: String,
    fields: Fields,
    body: String,
}

impl Older {
    /// Links it to the decision at `by`; the rest of its note stays.
    pub(crate) fn retire(mut self, vault: &Path, by: &str, now: i64) -> Option<()> {
        let before = self.fields.clone();
        self.fields.insert(SUPERSEDED_BY.into(), link(by));
        write_note(
            vault,
            &self.path,
            Some(&before),
            self.fields,
            &self.body,
            now,
        )
    }
}

/// The fields a save writes at `path`: `fields`, the links its `previous` ones hold, and one to
/// `older`, with that note when it is still to be retired. Reads only: a refusal has written nothing.
pub(crate) fn linked(
    vault: &Path,
    path: &str,
    previous: Option<&Fields>,
    mut fields: Fields,
    older: Option<&str>,
) -> Result<(Fields, Option<Older>), Failure> {
    for key in [SUPERSEDES, SUPERSEDED_BY, "citations"] {
        if let Some(held) = previous.and_then(|p| p.get(key)) {
            fields.insert(key.into(), held.clone());
        }
    }
    let Some(older) = older.map(note_path) else {
        return Ok((fields, None));
    };
    let root = vault.to_string_lossy();
    let refused = |why: &str| Failure::usage(format!("{older} cannot be superseded: {why}"));
    match scope(&root, &older) {
        Some(Ok(true)) => {}
        Some(Ok(false)) => {
            let message = format!("no decision at {older} to supersede");
            return Err(Failure::new("not_found", message));
        }
        Some(Err(why)) => return Err(refused(&format!("it is {why}"))),
        None => return Err(refused("it is no plain file")),
    }
    // The disk may not tell the case of a path apart.
    if older.eq_ignore_ascii_case(path) {
        return Err(refused("it is this same decision"));
    }
    let (was, body) = existing(vault, &older)
        .flatten()
        .ok_or_else(|| refused("its frontmatter does not parse"))?;
    if was.get("type") != Some(&json!("decision")) {
        return Err(refused("it is not a decision"));
    }
    refuse_foreign(&vault.join(&older), &was)?;
    let by = replaced_by(&root, &Value::Object(was.clone()));
    let retired = by.as_deref() == Some(path);
    if let Some(by) = by.filter(|_| !retired) {
        return Err(refused(&format!("{by} already replaced it")));
    }
    // Else two decisions could replace each other, and neither would be current.
    let own = previous.and_then(|p| replaced_by(&root, &Value::Object(p.clone())));
    if let Some(by) = own.filter(|_| !retired) {
        return Err(refused(&format!("{by} replaced {path} itself")));
    }
    let mut links = match fields.remove(SUPERSEDES) {
        Some(Value::Array(links)) => links,
        other => other.into_iter().collect(),
    };
    if !links.contains(&link(&older)) {
        links.push(link(&older));
    }
    fields.insert(SUPERSEDES.into(), Value::Array(links));
    let older = Older {
        path: older,
        fields: was,
        body,
    };
    Ok((fields, (!retired).then_some(older)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_written_by_hand_reads_too_and_one_that_leads_nowhere_does_not() {
        let dir = std::env::temp_dir().join(format!("mesa-supersede-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("wiki")).unwrap();
        std::fs::write(dir.join("wiki/new.md"), "New.\n").unwrap();
        let by = |kind: &str, link: &str| {
            let fields = json!({"type": kind, "superseded_by": link});
            replaced_by(&dir.to_string_lossy(), &fields)
        };
        let new = Some("wiki/new.md".to_owned());
        assert_eq!(by("decision", "[[wiki/new]]"), new);
        assert_eq!(by("decision", "[[wiki/new.md|the new one]]"), new);
        assert_eq!(by("note", "[[wiki/new]]"), None);
        assert_eq!(by("decision", "[[wiki/gone]]"), None);
        assert_eq!(by("decision", "[[../new]]"), None);
        assert_eq!(by("decision", "wiki/new"), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
