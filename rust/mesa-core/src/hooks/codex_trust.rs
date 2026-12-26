//! The trust Codex records for its hooks in `config.toml`, as core's agents/codex/hooks.ts reads it:
//! smol-toml's `parse` (shared/formats/toml.rs), then `trustSchema`, for each `hooks.state."<source>:<event>:<g>:<h>"`
//! table's `trusted_hash`. A file shared/formats/toml.rs leaves to the original, or a shape `trustSchema` refuses,
//! is `None`: the original then reads the file, or says why it cannot.

use std::path::Path;

use serde_json::{Map, Value, json};

/// Each state key, true when its `trusted_hash` is a non-empty string.
pub fn state(path: &Path) -> Option<Map<String, Value>> {
    let text = String::from_utf8(std::fs::read(path).ok()?).ok()?;
    let config = crate::shared::formats::toml::parse(&text)?;
    let mut trust = Map::new();
    // trustSchema: `hooks` and `hooks.state` optional objects, each state an object whose
    // `trusted_hash` is an optional string.
    let Some(hooks) = config.get("hooks") else {
        return Some(trust);
    };
    let Some(states) = hooks.as_object()?.get("state") else {
        return Some(trust);
    };
    for (key, state) in states.as_object()? {
        match state.as_object()?.get("trusted_hash") {
            None => {}
            Some(Value::String(hash)) => {
                trust.insert(key.clone(), json!(!hash.is_empty()));
            }
            Some(_) => return None,
        }
    }
    Some(trust)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<Map<String, Value>> {
        let dir =
            std::env::temp_dir().join(format!("mesa-trust-{}", crate::shared::state::uuid()?));
        std::fs::create_dir_all(&dir).ok()?;
        let file = dir.join("config.toml");
        std::fs::write(&file, text).ok()?;
        let read = state(&file);
        let _ = std::fs::remove_dir_all(&dir);
        read
    }

    #[test]
    fn reads_trust_and_refuses_what_it_cannot_judge() {
        let text = "model = \"o3\" # pick\nnotify = [\n  \"a\",\n  'b', # c\n]\n\n[mcp_servers.x]\nenv = { A = \"1\", B = 2 }\n\n[hooks.state.\"/h.json:stop:0:0\"]\ntrusted_hash = \"sha256:1\"\n[hooks.state.'/h.json:session_start:0:0']\ntrusted_hash = \"\"\n";
        let state = read(text).unwrap();
        assert_eq!(state.get("/h.json:stop:0:0"), Some(&json!(true)));
        assert_eq!(state.get("/h.json:session_start:0:0"), Some(&json!(false)));
        for bad in [
            "a = 1\na = 2\n",
            "[a]\n[a]\n",
            "hooks = 1\n",
            "[hooks.state.\"k\"]\ntrusted_hash = 1\n",
            "a = \"\"\"x\"\"\"\n",
            "a = 1979-05-27\n",
            "a = { b = 1, }\n",
            "a = 01\n",
            "a = 1 b\n",
        ] {
            assert!(read(bad).is_none(), "{bad}");
        }
    }
}
