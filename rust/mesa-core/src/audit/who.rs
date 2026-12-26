//! Who and which Mac: the person who signed in with their company, else the one the Managed config names,
//! and the Mac as it names it. It is the one owner of both.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::profile::managed::{self, Managed};

/// The company and the person a new record is stamped with; both none with no Managed config, or
/// one that cannot be used.
#[derive(Clone, Default)]
pub struct Who {
    pub org: Option<String>,
    pub person: Option<String>,
}

/// `text` unless it is a variable the device management did not fill in.
fn filled(text: Option<&str>) -> Option<String> {
    text.filter(|t| !t.is_empty() && !unfilled(t))
        .map(str::to_owned)
}

/// Whether `text` is a variable the device management left as it was.
pub fn unfilled(text: &str) -> bool {
    text.starts_with('$') || text.contains("{{")
}

fn managed() -> Option<Managed> {
    managed::current().ok().flatten()
}

pub fn now() -> Who {
    let Some(managed) = managed() else {
        return Who::default();
    };
    Who {
        org: filled(managed.only("org.id").as_str()),
        person: crate::signin::person(&managed)
            .or_else(|| filled(managed.only("org.person").as_str())),
    }
}

impl Who {
    /// Puts `org` and `person` in a record's `fields`, each when it is known.
    pub fn stamp(self, fields: &mut Map<String, Value>) {
        for (key, value) in [("org", self.org), ("person", self.person)] {
            if let Some(value) = value {
                fields.insert(key.into(), json!(value));
            }
        }
    }
}

/// This Mac: the name the company gives it, else a random one it keeps in ~/.mesa/mac-id. That one is
/// not the install count's, which stays anonymous.
pub fn mac() -> String {
    if let Some(name) = managed().and_then(|m| filled(m.only("audit.mac").as_str())) {
        return name;
    }
    let file = Path::new(&crate::profile::context::home()).join(".mesa/mac-id");
    let read = || {
        let text = std::fs::read_to_string(&file).ok()?;
        let id = text.trim();
        let ours = id
            .strip_prefix("mac-")
            .is_some_and(crate::shared::formats::schema::uuid);
        ours.then(|| id.to_owned())
    };
    read()
        .or_else(|| {
            let id = format!("mac-{}\n", crate::shared::state::uuid()?);
            // Another mesa may have made it meanwhile; one that does not read is replaced.
            let made = crate::shared::state::create_atomic(&file, id.as_bytes(), 0o600)?;
            if !made && read().is_none() {
                crate::shared::state::write_atomic(&file, id.as_bytes(), 0o600)?;
            }
            read()
        })
        .unwrap_or_else(|| "mac-unknown".into())
}
