//! The CLI's command table as data: `commands.json`, its owner (names, arguments, flags, examples,
//! the global flags and the version, which scripts/release/version.sh writes).

use std::sync::OnceLock;

use serde_json::{Map, Value};

pub struct Table {
    pub version: String,
    pub globals: Value,
    pub renamed: Map<String, Value>,
    pub commands: Value,
}

pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        // INFALLIBLE: the committed file, which every test reads.
        let mut raw: Map<String, Value> =
            serde_json::from_str(include_str!("../../commands.json")).expect("commands.json");
        let mut take = |key: &str| raw.remove(key).unwrap_or(Value::Null);
        Table {
            version: take("version").as_str().unwrap_or_default().to_owned(),
            globals: take("globals"),
            renamed: take("renamed").as_object().cloned().unwrap_or_default(),
            commands: take("commands"),
        }
    })
}

/// Whether a flag in `flags` takes a string (`Some(true)`), is a boolean, or is not there.
pub fn takes_string(flags: Option<&Value>, name: &str) -> Option<bool> {
    let flag = flags?.get(name)?;
    Some(flag.get("type").and_then(Value::as_str) == Some("string"))
}

impl Table {
    pub fn commands(&self) -> &[Value] {
        self.commands
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    /// The command whose name is the longest word prefix of `words`, as `match` in cli.ts.
    pub fn find(&self, words: &[String]) -> Option<&Value> {
        // The first of equal length, as the original's stable sort keeps it.
        self.commands()
            .iter()
            .rev()
            .filter(|c| {
                let name = c.get("name").and_then(Value::as_str).unwrap_or_default();
                name.split(' ')
                    .enumerate()
                    .all(|(i, w)| words.get(i).is_some_and(|given| given == w))
            })
            .max_by_key(|c| {
                c.get("name")
                    .and_then(Value::as_str)
                    .map_or(0, |n| n.encode_utf16().count())
            })
    }
}
