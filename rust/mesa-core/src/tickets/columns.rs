//! The columns a view's own tracker sets up for its board, one shape for every tracker: in the
//! tracker's order, each `{name, statuses}` with the ids of the statuses it holds (a ticket's
//! `statusId`), and the `category` and `color` of one that is a status itself.

use serde_json::{Value, json};

use crate::sources::fetch::{Got, Sources};
use crate::tickets::{clickup, github, jira, linear};

/// `view`'s columns; none when its tracker sets up none for what it lists.
pub(super) fn of(s: &Sources, view: &Value) -> Got<Option<Vec<Value>>> {
    match view["provider"].as_str() {
        Some("github") => Some(Ok(Some(github::columns()))),
        Some("linear") => linear::columns(s, view),
        Some("clickup") => clickup::columns(s, view),
        _ => jira::columns(s, view),
    }
}

/// The column that is the status `name`.
pub(super) fn of_status(id: &Value, name: &Value, category: &str, color: &Value) -> Value {
    let mut column = json!({"name": name, "statuses": [id], "category": category});
    if color.as_str().is_some_and(|c| !c.is_empty()) {
        column["color"] = color.clone();
    }
    column
}

/// `columns` with those of one name and category as one, where the first was: each team of a
/// Linear project has its own Todo.
pub(super) fn joined(columns: impl IntoIterator<Item = Value>) -> Vec<Value> {
    let mut all: Vec<Value> = Vec::new();
    for column in columns {
        let same = |x: &&mut Value| {
            x["category"] == column["category"]
                && super::views::same(
                    x["name"].as_str().unwrap_or_default(),
                    column["name"].as_str().unwrap_or_default(),
                )
        };
        match all.iter_mut().find(same).map(|x| &mut x["statuses"]) {
            Some(Value::Array(held)) => {
                held.extend(column["statuses"].as_array().into_iter().flatten().cloned());
            }
            _ => all.push(column),
        }
    }
    all
}
