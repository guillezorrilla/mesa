//! The Receipts of the chosen projects and of the sessions that move, at the same path, each saying it
//! is of the target profile.

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::profile::moves::item::{Shelf, Unit};
use crate::profile::moves::sort::{Look, Sorted, Verdict};
use crate::receipts::store;

pub(in crate::profile::moves) fn sort(look: &Look, sorted: &mut Sorted) -> Result<(), Failure> {
    let vault = &look.from.vault;
    let files = store::files(vault).ok_or_else(|| {
        let shown = vault.join("receipts").display().to_string();
        Failure::internal(format!("{shown}: the Receipts do not read"))
    })?;
    let sessions = sorted.sessions();
    for path in files {
        let bytes = std::fs::read(vault.join(&path)).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let Some(receipt) = store::read(vault, &path) else {
            if look.names.named(&text).ours {
                let unit = Unit::new("receipt", &path, &path);
                let why = "it does not read, so whose it is is not known";
                sorted.put(look, unit, Verdict::Stays(why.into()));
            }
            continue;
        };
        let field = |key: &str| receipt.fields.get(key).and_then(Value::as_str);
        // A vault may hold those of a third profile.
        if field("profile") != Some(&look.from.name) {
            continue;
        }
        let session = field("session").or(field("actor"));
        let asked = |id: &str| {
            let mut asks = sorted.asks.iter();
            asks.any(|(unit, _)| unit.kind == "session" && unit.id == id)
        };
        let verdict = match field("project") {
            Some(project) if look.chosen(project) => Verdict::unless(look.others(&text)),
            Some(_) => continue,
            None if session.is_some_and(|id| sessions.contains(id)) => {
                Verdict::unless(look.others(&text))
            }
            None if session.is_some_and(asked) => {
                look.ask("it is of a session that you decide on", &text)
            }
            None if look.names.named(&text).ours => {
                look.ask("it has no project, but mentions one that you move", &text)
            }
            None => continue,
        };
        let mut unit = unit(&receipt);
        let next = of_profile(&text, &look.to.name).into_bytes();
        unit.file(look.from, Shelf::Vault(path), Some(next))?;
        sorted.put(look, unit, verdict);
    }
    Ok(())
}

/// A Receipt as a person reads it: its summary without the note it ends in, and any other
/// `[[folder/note|words]]` as its words.
pub(super) fn unit(receipt: &store::Receipt) -> Unit {
    let summary = receipt.summary.trim_end_matches(['.', ' ']);
    let own = summary.rfind(" in [[").filter(|_| summary.ends_with("]]"));
    let mut parts = summary[..own.unwrap_or(summary.len())].split("[[");
    let mut title = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let (link, after) = part.split_once("]]").unwrap_or((part, ""));
        let words = link.rsplit(['|', '/']).next().unwrap_or_default();
        title += words;
        title += after;
    }
    Unit::new("receipt", &receipt.id, &title)
}

/// `text` with its frontmatter's `profile` as `name`.
fn of_profile(text: &str, name: &str) -> String {
    let line = crate::shared::formats::yaml::write(&json!({"profile": name}), None);
    let end = text[3..].find("\n---\n").map_or(text.len(), |at| at + 4);
    let (front, body) = text.split_at(end);
    let front: String = front
        .split_inclusive('\n')
        .map(|own| {
            if own.starts_with("profile:") {
                &*line
            } else {
                own
            }
        })
        .collect();
    front + body
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_frontmatter_says_whose_it_is() {
        let text = "---\nid: x\nprofile: default\nstatus: ok\n---\nprofile: default\n";
        let next = super::of_profile(text, "work");
        assert_eq!(
            next,
            "---\nid: x\nprofile: work\nstatus: ok\n---\nprofile: default\n"
        );
        // A name YAML would read as a number stays a text.
        assert!(super::of_profile(text, "123").contains("profile: \"123\"\n"));
    }
}
