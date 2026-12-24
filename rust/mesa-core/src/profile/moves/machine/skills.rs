//! The person's own Skills, from the folders the agents read them in. Those Mesa ships are there already.

use std::path::Path;

use super::chats::files;
use super::folder::item;
use super::keys;
use crate::cli::output::Failure;
use crate::profile::moves::item::{Item, Shelf, Unit};
use crate::profile::moves::shelves::home::LINK;
use crate::profile::moves::sort::Sorted;
use crate::sessions::native::history::env_dir;

pub(super) fn sort(sorted: &mut Sorted) -> Result<(), Failure> {
    let home = crate::profile::context::home();
    let under = |rel: &str| Path::new(&home).join(rel);
    let roots = [
        (
            "claude",
            env_dir("CLAUDE_CONFIG_DIR", &home, ".claude").join("skills"),
            ".claude/skills",
        ),
        ("agents", under(".agents/skills"), ".agents/skills"),
        (
            "antigravity",
            under(".gemini/antigravity-cli/skills"),
            ".gemini/antigravity-cli/skills",
        ),
    ];
    for (of, root, to) in &roots {
        for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let path = entry.path();
            let mut unit = Unit::new("skill", &format!("{of}/{name}"), &name);
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.is_symlink() {
                if path.to_str().is_some_and(crate::skills::service::mesa_link) {
                    continue;
                }
                // One Skill for more agents is often a link from one of these folders to another.
                let real = path.canonicalize().unwrap_or_default();
                let other = roots.iter().find_map(|(_, root, to)| {
                    let rel = real.strip_prefix(root.canonicalize().ok()?).ok()?;
                    Some(format!("{to}/{}", rel.to_str()?))
                });
                match other {
                    Some(other) => unit.items.push(link(&path, to, &name, &other)?),
                    None => {
                        let why = "it is a link to a folder that does not go";
                        sorted.stays.push((unit, why.into()));
                        continue;
                    }
                }
            } else if meta.is_dir() {
                for (rel, file) in files(&path) {
                    let named = rel
                        .split('/')
                        .any(|part| part == "node_modules" || part == ".git");
                    if named {
                        continue;
                    }
                    let Some(why) = keys::found(&file, &rel) else {
                        unit.items
                            .extend(item(&file, format!("{to}/{name}/{rel}"))?);
                        continue;
                    };
                    let title = format!("{name}/{rel}");
                    let id = format!("skill/{of}/{title}");
                    let mut asked = Unit::new("file", &id, &title);
                    asked
                        .items
                        .extend(item(&file, format!("{to}/{name}/{rel}"))?);
                    sorted.asks.push((asked, why));
                }
            }
            if !unit.items.is_empty() {
                sorted.goes.push(unit);
            }
        }
    }
    Ok(())
}

/// The link `name` in the folder `to`, to `other`, both under the home folder.
fn link(path: &Path, to: &str, name: &str, other: &str) -> Result<Item, Failure> {
    let up = "../".repeat(to.split('/').count());
    let was = crate::profile::moves::shelves::home::print(path)?.unwrap_or_default();
    Ok(Item {
        shelf: Shelf::Home(format!("{to}/{name}")),
        was,
        becomes: format!("{LINK}{up}{other}"),
        next: None,
        source: Some(path.to_owned()),
    })
}
