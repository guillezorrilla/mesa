//! The chat of a session, as its agent keeps it, on its way to a machine: where the agent there looks for
//! it by the folder's new path (docs/spikes/move-sessions-to-a-machine.md).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::antigravity::{self, Stage};
use crate::cli::output::Failure;
use crate::decisions::guardrail::patterns;
use crate::profile::moves::item::{Item, Shelf};
use crate::profile::moves::kinds::sessions::Record;
use crate::profile::moves::machine::folder::item;
use crate::profile::moves::machine::paths::Map;
use crate::sessions::native::history::{codex_home, env_dir, rollout_files};

/// Every chat of this Mac by its id, looked up once.
pub(in crate::profile::moves::machine) struct Chats {
    claude: BTreeMap<String, PathBuf>,
    codex: BTreeMap<String, PathBuf>,
    codex_home: PathBuf,
    antigravity: PathBuf,
    stage: Stage,
    /// Two sessions of one conversation have one file.
    taken: BTreeSet<Shelf>,
}

/// The chat of one session.
#[derive(Default)]
pub(in crate::profile::moves::machine) struct Chat {
    pub items: Vec<Item>,
    /// The kinds of key that are in it.
    pub found: BTreeSet<&'static str>,
    /// What the person has to know of how it goes on there.
    pub note: Option<&'static str>,
}

/// The name Claude Code gives a folder's chats: every character but letters and digits as `-`.
///
/// shortcut: it shortens a path of more than 200 characters in a way of its own; it finds a chat by its id
/// in any folder, so upgrade when it no longer does.
fn folder_name(path: &str) -> String {
    path.encode_utf16()
        .map(|unit| match u8::try_from(unit) {
            Ok(b) if b.is_ascii_alphanumeric() => char::from(b),
            _ => '-',
        })
        .collect()
}

/// The files under `dir`, by their path in it; links are left out.
pub(in crate::profile::moves::machine) fn files(dir: &Path) -> Vec<(String, PathBuf)> {
    let (mut found, mut left) = (Vec::new(), vec![String::new()]);
    while let Some(folder) = left.pop() {
        for entry in std::fs::read_dir(dir.join(&folder))
            .into_iter()
            .flatten()
            .flatten()
        {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let rel = format!("{folder}{name}");
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => left.push(format!("{rel}/")),
                Ok(kind) if kind.is_file() => found.push((rel, entry.path())),
                _ => {}
            }
        }
    }
    found.sort();
    found
}

impl Chats {
    pub fn new() -> Result<Chats, Failure> {
        let home = crate::profile::context::home();
        let mut claude = BTreeMap::new();
        let folders = env_dir("CLAUDE_CONFIG_DIR", &home, ".claude").join("projects");
        for folder in std::fs::read_dir(folders).into_iter().flatten().flatten() {
            for file in std::fs::read_dir(folder.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                let path = file.path();
                if path.extension().is_some_and(|e| e == "jsonl")
                    && let Some(id) = path.file_stem().and_then(|id| id.to_str())
                {
                    claude.insert(id.to_owned(), path);
                }
            }
        }
        let codex_home = codex_home(&home);
        let rollouts = rollout_files(&codex_home.join("sessions")).unwrap_or_default();
        let codex = rollouts.into_iter().filter_map(|path| {
            let stem = path.file_stem()?.to_str()?;
            let id = stem.get(stem.len().checked_sub(36)?..)?.to_owned();
            Some((id, path))
        });
        Ok(Chats {
            claude,
            codex: codex.collect(),
            codex_home,
            antigravity: Path::new(&home).join(".gemini/antigravity-cli"),
            stage: Stage::new()?,
            taken: BTreeSet::new(),
        })
    }

    fn add(&mut self, chat: &mut Chat, path: &Path, to: String) -> Result<(), Failure> {
        let Some(item) = item(path, to)? else {
            return Ok(());
        };
        if self.taken.insert(item.shelf.clone()) {
            let bytes = std::fs::read(path).unwrap_or_default();
            chat.found.extend(patterns::secret_in(&bytes));
            chat.items.push(item);
        }
        Ok(())
    }

    /// The chat of `record`, whose folder is `folder` here.
    pub fn of(
        &mut self,
        record: &Record,
        folder: Option<&str>,
        map: &Map,
    ) -> Result<Chat, Failure> {
        let text = |key: &str| record.get(key).and_then(Value::as_str);
        let mut chat = Chat::default();
        let id = text("agentSessionId").filter(|id| !id.contains('/'));
        let (Some(id), Some(folder)) = (id, folder) else {
            return Ok(chat);
        };
        let there = map.path(folder).unwrap_or_else(|| folder.to_owned());
        match text("agent") {
            Some("claude") => {
                if let Some(file) = self.claude.get(id).cloned() {
                    let to = format!(".claude/projects/{}/{id}", folder_name(&there));
                    // Its helpers' chats and long results are in a folder beside it.
                    for (rel, path) in files(&file.with_extension("")) {
                        self.add(&mut chat, &path, format!("{to}/{rel}"))?;
                    }
                    self.add(&mut chat, &file, format!("{to}.jsonl"))?;
                }
            }
            Some("antigravity") => {
                let to = ".gemini/antigravity-cli";
                let brain = self.antigravity.join("brain").join(id);
                for (rel, path) in files(&brain) {
                    self.add(&mut chat, &path, format!("{to}/brain/{id}/{rel}"))?;
                }
                let file = self.antigravity.join(format!("conversations/{id}.db"));
                if file.exists() {
                    let to = format!("{to}/conversations/{id}.db");
                    match antigravity::changed(&self.stage, &file, folder, &there) {
                        Some(copy) => {
                            self.add(&mut chat, &copy, to)?;
                            // The original is what tells whether it changed since.
                            if let Some(item) = chat.items.last_mut() {
                                let own = crate::profile::moves::shelves::home::print(&file)?;
                                item.was = own.unwrap_or_default();
                            }
                        }
                        None => {
                            chat.note = Some(
                                "its commands will not work there: Mesa does not know how this chat keeps its folder",
                            );
                            let more = file.with_file_name(format!("{id}.db-wal"));
                            self.add(&mut chat, &more, format!("{to}-wal"))?;
                            self.add(&mut chat, &file, to)?;
                        }
                    }
                }
            }
            Some("codex") => {
                if let Some(file) = self.codex.get(id).cloned()
                    && let Ok(rel) = file.strip_prefix(&self.codex_home)
                {
                    let to = format!(".codex/{}", rel.display());
                    self.add(&mut chat, &file, to)?;
                }
                chat.note = Some("going on with a copied Codex session was not tried");
            }
            _ => return Ok(chat),
        }
        if chat.items.is_empty() {
            chat.note =
                Some("its agent has no chat of it, so it can be read there and not gone on with");
        }
        Ok(chat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_folder_is_named_as_claude_code_names_it() {
        let name = folder_name("/home/otter/two words; t\u{e9}_x.y");
        assert_eq!(name, "-home-otter-two-words--t--x-y");
    }
}
