//! The Tasks of the sessions that move, a graph at a time.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::profile::moves::item::{Shelf, Unit};
use crate::profile::moves::shelves::lists::{self, List};
use crate::profile::moves::side::Side;
use crate::profile::moves::sort::{Look, Sorted, Verdict};

/// A task graph goes when all its sessions do and nothing in it is still to be done.
pub(in crate::profile::moves) fn sort(look: &Look, sorted: &mut Sorted) -> Result<(), Failure> {
    let bots = crate::bots::store::list(&look.from.call)?;
    let of_bots: Vec<String> = bots.iter().map(crate::bots::items::graph).collect();
    let mut graphs: BTreeMap<String, Vec<(String, Value)>> = BTreeMap::new();
    for (id, entry) in lists::all(look.from, List::Tasks)? {
        let graph = entry["task"]["graph"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if !of_bots.contains(&graph) {
            graphs.entry(graph).or_default().push((id, entry));
        }
    }
    let going = sorted.sessions();
    for (graph, entries) in graphs {
        let mut sessions: Vec<&str> = Vec::new();
        for task in entries.iter().map(|(_, e)| &e["task"]) {
            let attempts = task["attempts"].as_array().into_iter().flatten();
            sessions.extend(attempts.filter_map(|a| a["worker"].as_str()));
            sessions.extend(
                ["coordinator", "worker"]
                    .iter()
                    .filter_map(|k| task[*k].as_str()),
            );
        }
        if !sessions.iter().any(|id| going.contains(*id)) {
            continue;
        }
        let mut unit = Unit::new("tasks", &graph, &graph);
        let all = json!(entries.iter().map(|(_, e)| e).collect::<Vec<_>>()).to_string();
        let open = |(_, e): &(String, Value)| !crate::tasks::file::is_closed(&e["task"]);
        let verdict = if let Some(id) = sessions.iter().find(|id| !going.contains(**id)) {
            Verdict::Stays(format!("its session {id} stays"))
        } else if entries.iter().any(open) {
            Verdict::Stays("not all of its tasks are done".into())
        } else {
            Verdict::unless(look.others(&all))
        };
        for (id, entry) in &entries {
            unit.entry(List::Tasks, id, entry, entry);
        }
        sorted.put(look, unit, verdict);
    }
    Ok(())
}

/// The shelves of the Tasks of `graph`.
pub(in crate::profile::moves) fn graph(side: &Side, graph: &str) -> Result<Vec<Shelf>, Failure> {
    let all = lists::all(side, List::Tasks)?.into_iter();
    let own = all.filter(|(_, e)| e["task"]["graph"] == graph);
    Ok(own.map(|(id, _)| Shelf::List(List::Tasks, id)).collect())
}
