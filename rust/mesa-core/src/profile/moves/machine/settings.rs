//! The settings that go to a machine: each section that is not as a new profile has it, without what
//! signs in and what names something only a Mac has.

use serde_json::Value;

use super::paths::Map;
use crate::cli::output::Failure;
use crate::decisions::guardrail::patterns;
use crate::profile::moves::item::Unit;
use crate::profile::moves::shelves::lists::{self, List};
use crate::profile::moves::side::Side;
use crate::profile::moves::sort::Sorted;

/// The sections that stay, and why.
const STAY: [(&str, &str); 4] = [
    ("keys", "no key is copied"),
    ("phone", "a phone is paired with each computer by itself"),
    ("slack", "Slack is connected on each computer by itself"),
    (
        "sharing",
        "where shared sessions are kept is set up with its key",
    ),
];
/// The sections that are of one computer and that nobody misses.
const OWN: [&str; 4] = ["vault", "onboarding", "update", "application"];
/// How a path starts that only a Mac has.
const MAC: [&str; 7] = [
    "/Users/",
    "/Applications/",
    "/Volumes/",
    "/Library/",
    "/System/",
    "/opt/homebrew/",
    "/private/",
];

/// Why `value` cannot be used there.
fn unfit(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => {
            if let Some(kind) = patterns::secret(text) {
                return Some(format!("{kind} is in it"));
            }
            let path = MAC.iter().any(|start| text.contains(start));
            path.then(|| "it names a path of this Mac".to_owned())
        }
        Value::Array(all) => all.iter().find_map(unfit),
        Value::Object(all) => all.values().find_map(unfit),
        _ => None,
    }
}

pub(super) fn sort(from: &Side, map: &Map, sorted: &mut Sorted) -> Result<(), Failure> {
    let stays = |name: &str, why: String| (Unit::new("setting", name, name), why);
    for (section, value) in lists::all(from, List::Settings)? {
        if OWN.contains(&section.as_str()) {
            continue;
        }
        if let Some((_, why)) = STAY.iter().find(|(own, _)| *own == section) {
            sorted.stays.push(stays(&section, (*why).to_owned()));
            continue;
        }
        let mut next = value.clone();
        map.value(&mut next);
        match next.as_object_mut() {
            Some(parts) => parts.retain(|part, value| {
                let why = unfit(value);
                let name = format!("{section}.{part}");
                sorted
                    .stays
                    .extend(why.clone().map(|why| stays(&name, why)));
                why.is_none()
            }),
            None => {
                if let Some(why) = unfit(&next) {
                    sorted.stays.push(stays(&section, why));
                    continue;
                }
            }
        }
        let mut unit = Unit::new("setting", &section, &section);
        unit.entry(List::Settings, &section, &value, &next);
        sorted.goes.push(unit);
    }
    Ok(())
}
