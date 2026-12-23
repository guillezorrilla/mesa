//! The saved prompts that name the chosen projects.

use crate::cli::output::Failure;
use crate::profile::moves::item::Unit;
use crate::profile::moves::shelves::lists::{self, List};
use crate::profile::moves::sort::{Look, Sorted, Verdict};

/// A saved prompt has no project: only one that names a project that moves, and no other, goes by
/// itself.
pub(in crate::profile::moves) fn sort(look: &Look, sorted: &mut Sorted) -> Result<(), Failure> {
    for (key, prompt) in lists::all(look.from, List::Prompts)? {
        let name = prompt["name"].as_str().unwrap_or_default();
        let text = format!("{name}\n{}", prompt["text"].as_str().unwrap_or_default());
        let named = look.names.named(&text);
        let verdict = match (named.ours, look.others(&text)) {
            (true, other) => Verdict::unless(other),
            (false, None) => Verdict::Ask("it mentions no project".into()),
            (false, Some(_)) => continue,
        };
        let mut unit = Unit::new("prompt", name, name);
        unit.entry(List::Prompts, &key, &prompt, &prompt);
        sorted.put(look, unit, verdict);
    }
    Ok(())
}
