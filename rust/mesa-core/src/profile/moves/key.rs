//! What names a unit: `<kind>:<id>`, the text that `--take`, the journal and the line to a machine have.

use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct Key(String);

impl Key {
    pub fn new(kind: &str, id: &str) -> Key {
        Key(format!("{kind}:{id}"))
    }

    pub fn project(name: &str) -> Key {
        Key::new("project", name)
    }

    /// What a person typed: it may name nothing.
    pub fn typed(text: &str) -> Key {
        Key(text.to_owned())
    }

    pub fn kind(&self) -> &str {
        self.0.split_once(':').map_or("", |(kind, _)| kind)
    }

    pub fn id(&self) -> &str {
        self.0.split_once(':').map_or(&self.0, |(_, id)| id)
    }

    /// The id of one of `kind`.
    pub fn of(&self, kind: &str) -> Option<&str> {
        (self.kind() == kind).then(|| self.id())
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_its_text_on_disk_and_an_id_may_have_a_colon() {
        let key = Key::new("setting", "a:b");
        assert_eq!(serde_json::to_value(&key).unwrap(), "setting:a:b");
        assert_eq!((key.of("setting"), key.of("a")), (Some("a:b"), None));
        assert_eq!(Key::typed("tide").id(), "tide");
        let all: std::collections::BTreeMap<Key, u8> = [(key, 1)].into();
        assert_eq!(serde_json::to_string(&all).unwrap(), r#"{"setting:a:b":1}"#);
    }
}
