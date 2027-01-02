//! What an Antigravity session of a bot that only reads may do: the one rule its hook
//! (bots/advisor/plan.rs) and, for what the hook did not stop, its host (agents/antigravity/acp.rs) hold it to.
//! Claude Code has rules of its own for its files, and its hook asks the same of a command and a connector.

mod shell;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::agents::antigravity::servers::connector;
use crate::bots::home::reads::names_secrets;

/// Where the person's own skills are, in Antigravity's folder.
const SKILLS: [&str; 3] = [
    "config/skills",
    "antigravity-cli/skills",
    "antigravity-cli/builtin",
];

#[derive(Clone, Default)]
pub struct OnlyReads {
    cwd: PathBuf,
    /// The folders it reads, without links.
    folders: Vec<PathBuf>,
    /// Where each conversation has a folder for what it keeps.
    brains: Vec<PathBuf>,
    /// The connector tools found to only read.
    known: Arc<Mutex<HashSet<String>>>,
}

/// Where Mesa keeps the skills that projects link to.
pub fn library() -> PathBuf {
    let home = crate::profile::context::home();
    PathBuf::from(crate::shared::assets::skills_dir(&home).unwrap_or_default())
}

/// The folders in `folder`, and itself.
fn with_inner(folder: PathBuf) -> Vec<PathBuf> {
    let inner = std::fs::read_dir(&folder).into_iter().flatten().flatten();
    let inner: Vec<PathBuf> = inner.map(|entry| entry.path()).collect();
    std::iter::once(folder).chain(inner).collect()
}

impl OnlyReads {
    /// Of a session in `cwd` that reads `folders` too, whose Antigravity has the folder `gemini`. `library` has Mesa's
    /// skills, which a project links to.
    pub fn of(cwd: &Path, folders: &[String], gemini: &[PathBuf], library: &Path) -> OnlyReads {
        let real = |all: Vec<PathBuf>| -> Vec<PathBuf> {
            let real = all.iter().filter_map(|folder| folder.canonicalize().ok());
            real.collect()
        };
        let mut all = vec![cwd.to_owned(), library.to_owned()];
        all.extend(folders.iter().map(PathBuf::from));
        for root in gemini {
            // A skill of the person's can be a link, which is theirs to make; a project's is not.
            all.extend(SKILLS.iter().flat_map(|own| with_inner(root.join(own))));
            let plugins = with_inner(root.join("config/plugins")).into_iter().skip(1);
            all.extend(plugins.map(|plugin| plugin.join("skills")));
        }
        let brains = gemini.iter().map(|root| root.join("antigravity-cli/brain"));
        OnlyReads {
            cwd: cwd.to_owned(),
            folders: real(all),
            brains: real(brains.collect()),
            known: Arc::default(),
        }
    }

    /// Keeps that the connector tool `tool` only reads.
    pub fn learn(&self, tool: &str) {
        let mut known = self.known.lock().unwrap_or_else(|e| e.into_inner());
        known.insert(tool.to_owned());
    }

    pub fn knows(&self, tool: &str) -> bool {
        let known = self.known.lock().unwrap_or_else(|e| e.into_inner());
        known.contains(tool)
    }

    /// Whether `word`, said in the folder `base`, is no file, or one that `conversation` may read.
    fn readable(&self, conversation: &str, base: &Path, word: &str) -> bool {
        if names_secrets(&Value::from(word)) {
            return false;
        }
        // A file that is not there has nothing to read.
        let Ok(real) = base.join(word).canonicalize() else {
            return true;
        };
        let own = |brain: &PathBuf| real.starts_with(brain.join(conversation));
        !names_secrets(&Value::from(real.to_string_lossy()))
            && (self.folders.iter().any(|folder| real.starts_with(folder))
                || !conversation.is_empty() && self.brains.iter().any(own))
    }

    /// Whether `conversation` may call Antigravity's tool `name` with `args`; `reads` tells of a connector's tool. What is
    /// not named here is refused, as are the web, other agents and a question, which nobody would answer.
    pub fn may(
        &self,
        conversation: &str,
        name: &str,
        args: &Value,
        reads: impl FnOnce(&str) -> bool,
    ) -> bool {
        let text = |key: &str| args[key].as_str().filter(|t| !t.is_empty());
        let readable = |base: &Path, word: &str| self.readable(conversation, base, word);
        match name {
            "run_command" => {
                let folder = text("Cwd").map_or(self.cwd.clone(), |cwd| self.cwd.join(cwd));
                readable(&folder, ".")
                    && text("CommandLine")
                        .is_some_and(|command| shell::may(command, &folder, readable))
            }
            "call_mcp_tool" => {
                let tool = text("ServerName").zip(text("ToolName"));
                !names_secrets(&args["Arguments"])
                    && tool.is_some_and(|(server, tool)| reads(&connector(server, tool)))
            }
            // Each word of it, as versions differ in which one is the path. It opens a home and an address too.
            "read_file" | "view_file" | "list_dir" => {
                let mut words = args.as_object().into_iter().flat_map(|args| args.values());
                words.all(|word| {
                    word.as_str().is_none_or(|word| {
                        !word.starts_with('~') && !word.contains("://") && readable(&self.cwd, word)
                    })
                })
            }
            // The commands it may run, as they run.
            "manage_task" | "command_status" => true,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn it_reads_its_folders_and_what_says_it_reads_and_does_nothing_else() {
        let base = std::env::temp_dir().join(format!(
            "mesa-reads-{}",
            crate::shared::state::uuid().unwrap()
        ));
        let (cove, reef, far) = (base.join("cove"), base.join("reef"), base.join("far"));
        for folder in [&cove, &reef, &far] {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join("tides.md"), "x").unwrap();
        }
        let link = |to: &Path, from: PathBuf| std::os::unix::fs::symlink(to, from).unwrap();
        link(&far, cove.join("out"));
        std::fs::write(cove.join(".env"), "x").unwrap();
        link(&cove.join(".env"), cove.join("notes.md"));
        std::fs::create_dir_all(cove.join(".agents/skills")).unwrap();
        link(&far, cove.join(".agents/skills/x"));
        let gemini = base.join("g");
        for folder in [
            "config/skills",
            "antigravity-cli/brain/c1",
            "antigravity-cli/brain/c2",
        ] {
            std::fs::create_dir_all(gemini.join(folder)).unwrap();
        }
        let brain = gemini.join("antigravity-cli/brain");
        std::fs::write(brain.join("c1/a.md"), "x").unwrap();
        std::fs::write(brain.join("c2/a.md"), "x").unwrap();
        std::fs::create_dir_all(base.join("mine")).unwrap();
        std::fs::write(base.join("mine/SKILL.md"), "x").unwrap();
        link(&base.join("mine"), gemini.join("config/skills/a"));
        let own = OnlyReads::of(
            &cove,
            &[reef.display().to_string()],
            std::slice::from_ref(&gemini),
            &base.join("library"),
        );
        let may = |name: &str, args: Value| {
            own.may("c1", name, &args, |tool| tool == "mcp__tide_log__read_note")
        };
        let read = |path: PathBuf| may("read_file", json!({"Path": path}));
        assert!(read(cove.join("tides.md")) && read(reef.join("tides.md")));
        assert!(read(gemini.join("config/skills/a/SKILL.md")));
        assert!(!read(far.join("tides.md")) && !read(cove.join("out/tides.md")));
        assert!(!read(cove.join("../far/tides.md")) && !read(cove.join(".env")));
        // A link leads where it leads, whatever it is called.
        assert!(!read(cove.join("notes.md")) && !read(cove.join(".agents/skills/x/tides.md")));
        assert!(read(brain.join("c1/a.md")) && !read(brain.join("c2/a.md")));
        assert!(!read("~/a".into()) && !read("file:///etc/hosts".into()));
        let two = json!({"Path": cove.join("tides.md"), "AbsolutePath": far.join("tides.md")});
        assert!(!may("view_file", two));
        let cat = |file: PathBuf| {
            may(
                "run_command",
                json!({"CommandLine": format!("cat {}", file.display())}),
            )
        };
        assert!(
            cat(cove.join("tides.md")) && !cat(far.join("tides.md")) && !cat(cove.join("notes.md"))
        );
        assert!(may("run_command", json!({"CommandLine": "git status"})));
        assert!(!may(
            "run_command",
            json!({"CommandLine": "git status", "Cwd": far})
        ));
        assert!(!may("run_command", json!({"CommandLine": "touch a"})));
        let call = |tool: &str, arguments: Value| {
            may(
                "call_mcp_tool",
                json!({"ServerName": "tide.log", "ToolName": tool, "Arguments": arguments}),
            )
        };
        assert!(call("read_note", json!({})));
        assert!(!call("write_note", json!({})));
        assert!(!call("read_note", json!({"path": "/srv/.env"})));
        for no in [
            "write_file",
            "grep_search",
            "edit_file",
            "search_web",
            "invoke_subagent",
            "schedule",
            "list_resources",
            "ask_question",
            "new",
        ] {
            assert!(!may(no, json!({})), "{no}");
        }
        std::fs::remove_dir_all(base).unwrap();
    }
}
