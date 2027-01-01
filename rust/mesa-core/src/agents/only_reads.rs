//! What an Antigravity session of a bot that only reads may do: the one rule its hook
//! (bots/advisor/plan.rs) and, for what the hook did not stop, its host (agents/antigravity/acp.rs) hold it to.
//! Claude Code has rules of its own for its files, and its hook asks the same of a command and a connector.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::agents::antigravity::servers::connector;
use crate::bots::advisor::reads::only_unasked;
use crate::bots::home::reads::names_secrets;

/// Where Antigravity keeps what it reads for itself, in its folder.
const ITS_OWN: [&str; 4] = [
    "config/skills",
    "config/plugins",
    "antigravity-cli/builtin",
    "antigravity-cli/brain",
];

#[derive(Clone, Default)]
pub struct OnlyReads {
    /// The folders it reads, without links.
    folders: Vec<PathBuf>,
    /// Where skills are, which can be links to Mesa's library.
    skills: Vec<PathBuf>,
    /// The connector tools found to only read.
    known: Arc<Mutex<HashSet<String>>>,
}

impl OnlyReads {
    /// Of a session in `cwd` that reads `folders` too, whose Antigravity has the folder `gemini`.
    pub fn of(cwd: &Path, folders: &[String], gemini: &[PathBuf]) -> OnlyReads {
        let all = std::iter::once(cwd.to_owned()).chain(folders.iter().map(PathBuf::from));
        let own = gemini
            .iter()
            .flat_map(|root| ITS_OWN.map(|own| root.join(own)));
        OnlyReads {
            folders: all
                .filter_map(|folder| folder.canonicalize().ok())
                .collect(),
            skills: own.chain([cwd.join(".agents/skills")]).collect(),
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

    fn inside(&self, path: &str) -> bool {
        let path = Path::new(path);
        let plain = path.is_absolute() && !path.components().any(|c| c == Component::ParentDir);
        let under =
            |all: &[PathBuf], path: &Path| all.iter().any(|folder| path.starts_with(folder));
        if plain && under(&self.skills, path) {
            return true;
        }
        match path.canonicalize() {
            Ok(real) => under(&self.folders, &real),
            // A file that is not there has nothing to read.
            Err(_) => plain,
        }
    }

    /// Whether it may call Antigravity's tool `name` with `args`; `reads` tells of a connector's tool. What is not named
    /// here is refused, as are the web, other agents and a question, which nobody would answer.
    pub fn may(&self, name: &str, args: &Value, reads: impl FnOnce(&str) -> bool) -> bool {
        let text = |keys: &[&str]| {
            keys.iter()
                .find_map(|key| args[*key].as_str())
                .filter(|t| !t.is_empty())
        };
        let readable = |path: &str| self.inside(path) && !names_secrets(&Value::from(path));
        match name {
            "run_command" => {
                text(&["CommandLine"]).is_some_and(only_unasked)
                    && text(&["Cwd"]).is_none_or(|folder| self.inside(folder))
            }
            "call_mcp_tool" => {
                let tool = text(&["ServerName"]).zip(text(&["ToolName"]));
                !names_secrets(&args["Arguments"])
                    && tool.is_some_and(|(server, tool)| reads(&connector(server, tool)))
            }
            "read_file" | "view_file" | "list_dir" => text(&[
                "Path",
                "AbsolutePath",
                "FilePath",
                "TargetFile",
                "DirectoryPath",
            ])
            .is_some_and(readable),
            // With none it searches the folder it works in.
            "grep_search" | "find_by_name" => {
                text(&["SearchPath", "SearchDirectory", "Path", "DirectoryPath"])
                    .is_none_or(readable)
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
        std::os::unix::fs::symlink(&far, cove.join("out")).unwrap();
        let gemini = base.join("g");
        let own = OnlyReads::of(
            &cove,
            &[reef.display().to_string()],
            std::slice::from_ref(&gemini),
        );
        let may = |name: &str, args: Value| {
            own.may(name, &args, |tool| tool == "mcp__tide_log__read_note")
        };
        let read = |path: PathBuf| may("read_file", json!({"Path": path}));
        assert!(read(cove.join("tides.md")) && read(reef.join("tides.md")));
        assert!(read(gemini.join("config/skills/a/SKILL.md")));
        assert!(!read(far.join("tides.md")) && !read(cove.join("out/tides.md")));
        assert!(!read(cove.join("../far/tides.md")) && !read(cove.join(".env")));
        assert!(may("grep_search", json!({"Query": "tide"})));
        assert!(!may(
            "grep_search",
            json!({"Query": "tide", "SearchPath": far})
        ));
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
