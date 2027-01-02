//! The folder one `agy acp` starts with in place of `~/.gemini` (`--gemini-dir`): the person's own, by links, but for
//! the files that say which servers it has and, for a bot that only reads, what it may do unasked. Nothing
//! of the person's is changed, and its conversations stay where they are.

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::agents::antigravity::servers::Servers;
use crate::agents::apps::key;
use crate::agents::permission_modes::READ;
use crate::cli::output::Failure;
use crate::shared::state::{read_object, written};
use crate::vault::kept_git::private_folder;

const MCP: &str = "mcp_config.json";
const HOOKS: &str = "hooks.json";

/// What one launch has of its own.
pub(crate) struct Own {
    root: PathBuf,
    pub servers: Servers,
}

/// What a launch is kept from.
pub(crate) struct Kept<'a> {
    /// The bot's `appsOff`.
    pub off: &'a [Value],
    /// It only reads, held to it by this mesa's hook.
    pub only_reads: Option<&'a [String]>,
    /// Where it works.
    pub cwd: &'a Path,
}

fn failed(what: &Path, e: std::io::Error) -> Failure {
    Failure::internal(format!("cannot prepare {}: {e}", what.display()))
}

/// Each entry of `from` but `except`, as a link in `to`.
fn links(from: &Path, to: &Path, except: &[&str]) -> Result<(), Failure> {
    private_folder(to)?;
    for entry in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let name = entry.file_name();
        if !except.iter().any(|own| name == *own) {
            symlink(entry.path(), to.join(&name)).map_err(|e| failed(to, e))?;
        }
    }
    Ok(())
}

fn put(file: &Path, settings: &Map<String, Value>) -> Result<(), Failure> {
    let text = Value::Object(settings.clone()).to_string();
    written(file, text.as_bytes(), 0o600)
}

/// The servers of the `mcp_config.json` in `folder`.
fn given(folder: &Path) -> Map<String, Value> {
    match read_object(&folder.join(MCP)).remove("mcpServers") {
        Some(Value::Object(all)) => all,
        _ => Map::new(),
    }
}

/// The servers of the `mcp_config.json` in `from` without those of `off`, written in `to` when one is left out and
/// linked when not.
fn servers(from: &Path, to: &Path, off: &[Value]) -> Result<Map<String, Value>, Failure> {
    let mut all = given(from);
    let before = all.len();
    let off: Vec<String> = off
        .iter()
        .filter_map(|a| a["name"].as_str())
        .map(key)
        .collect();
    all.retain(|name, _| !off.contains(&key(name)));
    if all.len() < before {
        let mut config = read_object(&from.join(MCP));
        config.insert("mcpServers".into(), json!(all));
        put(&to.join(MCP), &config)?;
    } else if from.join(MCP).exists() {
        symlink(from.join(MCP), to.join(MCP)).map_err(|e| failed(to, e))?;
    }
    Ok(all)
}

/// The person's `settings` with nothing in them that is allowed unasked; what they deny stays.
fn asks(mut settings: Map<String, Value>) -> Map<String, Value> {
    settings.shift_remove("trustedWorkspaces");
    let theirs = settings.get("permissions").map(|p| p["deny"].clone());
    let mut deny = match theirs {
        Some(Value::Array(theirs)) => theirs,
        _ => Vec::new(),
    };
    deny.extend(["write_file(*)", "edit_file(*)"].map(Value::from));
    settings.insert("permissions".into(), json!({"allow": [], "deny": deny}));
    settings.insert("toolPermission".into(), json!("request-review"));
    settings.insert("agentMode".into(), json!(""));
    settings
}

/// Removes what a host that was killed left in `hosts`, which can hold a server's keys.
fn sweep(hosts: &Path, home: &Path) {
    for entry in std::fs::read_dir(hosts).into_iter().flatten().flatten() {
        let folder = entry.path();
        let left = folder.extension().is_some_and(|e| e == EXTENSION)
            && std::os::unix::net::UnixStream::connect(folder.with_extension("sock")).is_err();
        if left {
            Own::remove(&folder, home);
        }
    }
}

/// Of the folder, beside its session's socket.
pub(crate) const EXTENSION: &str = "gemini";

impl Own {
    /// What the session of `record` needs; none when nothing is kept from it.
    pub fn of(
        record: &Map<String, Value>,
        cwd: &Path,
        socket: &Path,
    ) -> Result<Option<Own>, Failure> {
        let off = record.get("appsOff").and_then(Value::as_array);
        let reads = record
            .get("permissionMode")
            .is_some_and(|mode| mode == READ);
        if !reads && off.is_none_or(Vec::is_empty) {
            return Ok(None);
        }
        let me = crate::shared::self_path::me()
            .ok_or_else(|| Failure::internal("cannot find mesa's own path"))?;
        let kept = Kept {
            off: off.map_or(&[], Vec::as_slice),
            only_reads: reads.then_some(me.as_slice()),
            cwd,
        };
        let home = crate::profile::context::home();
        Own::made(socket, Path::new(&home), &kept).map(Some)
    }

    /// The folder of the session whose socket is `socket`, made anew.
    pub fn made(socket: &Path, home: &Path, kept: &Kept) -> Result<Own, Failure> {
        sweep(socket.parent().unwrap_or(Path::new("/")), home);
        let root = socket.with_extension(EXTENSION);
        if root.exists() {
            std::fs::remove_dir_all(&root).map_err(|e| failed(&root, e))?;
        }
        let mut own = Own {
            root,
            servers: Servers::default(),
        };
        own.fill(&home.join(".gemini"), kept)?;
        Ok(own)
    }

    fn fill(&mut self, theirs: &Path, kept: &Kept) -> Result<(), Failure> {
        let reads = kept.only_reads.is_some();
        links(theirs, &self.root, &["config", "antigravity-cli"])?;
        let (from, to) = (theirs.join("config"), self.root.join("config"));
        // What is the project's own holds rules too, and a hook can say yes.
        let rules: &[&str] = match reads {
            true => &[MCP, "plugins", HOOKS, "config.json", "projects"],
            false => &[MCP, "plugins"],
        };
        links(&from, &to, rules)?;
        self.servers.add(servers(&from, &to, kept.off)?);
        let plugins = to.join("plugins");
        private_folder(&plugins)?;
        for plugin in std::fs::read_dir(from.join("plugins"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let (from, to) = (plugin.path(), plugins.join(plugin.file_name()));
            if !from.is_dir() {
                continue;
            }
            links(&from, &to, if reads { &[MCP, HOOKS] } else { &[MCP] })?;
            self.servers
                .of_plugin(&from, servers(&from, &to, kept.off)?);
        }
        // Antigravity starts those of the folder it works in whatever it is told.
        for folder in crate::agents::apps::upward(&[&kept.cwd.to_string_lossy()]) {
            let folder = folder.join(".agents");
            self.servers.add(given(&folder));
            for plugin in std::fs::read_dir(folder.join("plugins"))
                .into_iter()
                .flatten()
                .flatten()
            {
                self.servers
                    .of_plugin(&plugin.path(), given(&plugin.path()));
            }
        }
        let (from, to) = (
            theirs.join("antigravity-cli"),
            self.root.join("antigravity-cli"),
        );
        for data in ["conversations", "brain"] {
            std::fs::create_dir_all(from.join(data)).map_err(|e| failed(&from, e))?;
        }
        links(&from, &to, if reads { &["settings.json"] } else { &[] })?;
        if let Some(me) = kept.only_reads {
            put(
                &to.join("settings.json"),
                &asks(read_object(&from.join("settings.json"))),
            )?;
            let mut config = read_object(&theirs.join("config/config.json"));
            if let Some(Value::Object(user)) = config.get_mut("userSettings") {
                user.shift_remove("globalPermissionGrants");
            }
            put(&self.root.join("config/config.json"), &config)?;
            let hooks = super::hooks::only_reads(me);
            put(&self.root.join("config").join(HOOKS), &hooks)?;
        }
        Ok(())
    }

    pub fn args(&self) -> Vec<String> {
        vec![
            "--gemini-dir".to_owned(),
            self.root.to_string_lossy().into_owned(),
        ]
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Its host ended. What Antigravity saved over a link, or made new, goes where the link led.
    pub fn remove(root: &Path, home: &Path) {
        let linked = |path: &Path| path.symlink_metadata().is_ok_and(|m| m.is_symlink());
        // Its own rules are there for one that only reads.
        let reads =
            !linked(&root.join("config").join(HOOKS)) && root.join("config").join(HOOKS).exists();
        let ours: &[&str] = match reads {
            true => &[MCP, HOOKS, "settings.json", "config.json"],
            false => &[MCP],
        };
        for folder in ["", "config", "antigravity-cli"] {
            let to = home.join(".gemini").join(folder);
            for entry in std::fs::read_dir(root.join(folder))
                .into_iter()
                .flatten()
                .flatten()
            {
                let (from, name) = (entry.path(), entry.file_name());
                let saved =
                    !linked(&from) && from.is_file() && !ours.iter().any(|own| name == *own);
                if saved {
                    let _ = std::fs::copy(&from, to.join(&name));
                }
            }
        }
        let _ = std::fs::remove_dir_all(root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launch_has_its_own_rules_and_servers_and_the_persons_stay() {
        let base = std::env::temp_dir().join(format!(
            "mesa-own-{}",
            crate::shared::state::uuid().unwrap()
        ));
        let gemini = base.join(".gemini");
        let cove = gemini.join("config/plugins/cove");
        std::fs::create_dir_all(cove.join("skills")).unwrap();
        std::fs::create_dir_all(gemini.join("config/projects")).unwrap();
        std::fs::create_dir_all(gemini.join("antigravity-cli")).unwrap();
        let two =
            r#"{"mcpServers": {"reef.log": {"command": "true"}, "tides": {"command": "true"}}}"#;
        std::fs::write(gemini.join("config").join(MCP), two).unwrap();
        std::fs::write(cove.join(MCP), two).unwrap();
        std::fs::write(gemini.join("config").join(HOOKS), "{}").unwrap();
        let grants = r#"{"userSettings": {"globalPermissionGrants": {"allow": ["command(*)"]}, "host": "a"}}"#;
        std::fs::write(gemini.join("config/config.json"), grants).unwrap();
        let settings = r#"{"model": "m", "trustedWorkspaces": ["/"], "permissions": {"allow": ["mcp(*)"], "deny": ["command(rm)"]}}"#;
        std::fs::write(gemini.join("antigravity-cli/settings.json"), settings).unwrap();
        let hosts = base.join("hosts");
        std::fs::create_dir_all(hosts.join("old.gemini")).unwrap();
        let off = [json!({"name": "reef-log"})];
        let me = ["mesa".to_owned()];
        let of = |only_reads| {
            Own::made(
                &hosts.join("a.sock"),
                &base,
                &Kept {
                    off: &off,
                    only_reads,
                    cwd: &base,
                },
            )
            .unwrap()
        };

        let own = of(None);
        assert!(!hosts.join("old.gemini").exists());
        let root = own.root().to_owned();
        let given = read_object(&root.join("config").join(MCP));
        assert!(given["mcpServers"].get("reef.log").is_none());
        assert!(root.join("config").join(HOOKS).is_symlink());
        assert!(root.join("antigravity-cli/settings.json").is_symlink());
        assert!(root.join("config/plugins/cove/skills").is_symlink());
        // As a save that puts a new file in its place.
        let saved = root.join("antigravity-cli/settings.json");
        std::fs::remove_file(&saved).unwrap();
        std::fs::write(&saved, settings.replace("\"m\"", "\"n\"")).unwrap();
        Own::remove(&root, &base);
        assert!(!root.exists() && gemini.join("config").join(HOOKS).exists());
        let theirs = gemini.join("antigravity-cli/settings.json");
        assert_eq!(read_object(&theirs)["model"], "n");
        assert_eq!(
            std::fs::read_to_string(gemini.join("config").join(MCP)).unwrap(),
            two
        );
        std::fs::write(&theirs, settings).unwrap();

        of(Some(&me));
        let set = read_object(&root.join("antigravity-cli/settings.json"));
        assert_eq!(set["permissions"]["allow"], json!([]));
        assert_eq!(set["permissions"]["deny"][0], "command(rm)");
        assert!(set["model"] == "m" && !set.contains_key("trustedWorkspaces"));
        let config = read_object(&root.join("config/config.json"));
        assert_eq!(config["userSettings"], json!({"host": "a"}));
        assert!(!root.join("config/projects").exists());
        assert!(root.join("antigravity-cli/conversations").is_symlink());
        let kept = std::fs::read_to_string(gemini.join("antigravity-cli/settings.json")).unwrap();
        assert_eq!(kept, settings);
        assert_eq!(std::fs::read_to_string(cove.join(MCP)).unwrap(), two);
        std::fs::remove_dir_all(base).unwrap();
    }
}
