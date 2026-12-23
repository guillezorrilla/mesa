//! The chosen projects' own entries, with the tickets and views each follows.

use serde_json::Value;

use crate::cli::output::Failure;
use crate::profile::moves::item::Unit;
use crate::profile::moves::shelves::lists::{self, List};
use crate::profile::moves::shelves::tickets;
use crate::profile::moves::sort::{Look, Sorted, Verdict};

/// Each project's entry, without the scripts this profile approved: the target asks again.
pub(in crate::profile::moves) fn sort(look: &Look, sorted: &mut Sorted) -> Result<(), Failure> {
    let going = sorted.sessions();
    let (all, views) = (tickets::all(look.from)?, tickets::all_views(look.from)?);
    for project in look.projects {
        let name = &project.name;
        let mut next = project.entry.clone();
        if let Some(entry) = next.as_object_mut() {
            entry.shift_remove("approved");
            if let Some(order) = entry.get_mut("sessionOrder").and_then(Value::as_array_mut) {
                order.retain(|id| id.as_str().is_some_and(|id| going.contains(id)));
            }
            if let Some(files) = entry.get_mut("logFiles").and_then(Value::as_array_mut) {
                let all = files.len();
                files.retain(|file| look.others(file.as_str().unwrap_or_default()).is_none());
                if files.len() < all {
                    let message = format!("Log files of {name} that name other projects stay out");
                    sorted.notes.push(message);
                }
            }
        }
        let title = project.entry["label"].as_str().unwrap_or(name);
        let mut unit = Unit::new("project", name, title);
        unit.entry(
            List::Registry,
            &lists::key(&project.entry),
            &project.entry,
            &next,
        );
        sorted.put(look, unit, Verdict::Goes);
        if let Some(other) = look.others(&format!("{} {title}", project.path)) {
            let message = format!("{name} arrives as {title} in {}: {other}", project.path);
            sorted.notes.push(message);
        }
        let Some(entry) = all.get(name) else { continue };
        let mut unit = Unit::new("tickets", name, &format!("Tickets of {name}"));
        let mut said = entry.to_string();
        unit.entry(List::Tickets, name, entry, entry);
        for (key, view) in tickets::followed(entry).filter_map(|key| views.get_key_value(&key)) {
            said.push_str(&view.to_string());
            unit.entry(List::Views, key, view, view);
        }
        sorted.put(look, unit, Verdict::unless(look.others(&said)));
    }
    Ok(())
}
