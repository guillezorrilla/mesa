//! `mesa sidebar tabs` (the CLI's commands/sidebar.ts): the tabs `sidebarTabs` (core's
//! profile/sidebar-tabs.ts) reads from the config, and the style; `--show`, `--hide` or `--order`
//! first set `sidebar.tabs` (`withTabShown`, `withTabOrder`) through `config set`.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

const OPTIONAL: [&str; 2] = ["reviews", "logs"];

fn label(id: &str) -> &'static str {
    match id {
        "sessions" => "Sessions",
        "projects" => "Projects",
        "reviews" => "Reviews",
        _ => "Logs",
    }
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let given = ["show", "hide", "order"]
        .iter()
        .filter(|f| call.values.given(f))
        .count();
    if given > 1 {
        return Some(crate::cli::output::usage_error(
            call.json,
            "give one of --show, --hide or --order",
        ));
    }
    let mut config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    if given == 1 {
        // What the company manages shows here and is never written to the profile.
        let own = match crate::profile::config::opened_own(call) {
            Ok(own) => own,
            Err(failure) => return Some(failure.answer(call.json)),
        };
        let tabs = tabs(&own);
        let next = match (call.values.value("order"), call.values.value("show")) {
            (Some(order), _) => with_order(&tabs, &order.split(',').collect::<Vec<_>>()),
            (None, Some(id)) => with_shown(&tabs, id, true),
            (None, None) => with_shown(&tabs, call.values.value("hide").unwrap_or_default(), false),
        };
        let next = match next {
            Ok(next) => next,
            Err(failure) => return Some(failure.answer(call.json)),
        };
        config = match crate::profile::config_set::set(call, "sidebar.tabs", json!(next)) {
            Ok(config) => config,
            Err(code) => return Some(code),
        };
    }
    let tabs = tabs(&config);
    let style = config["sidebar"]["tabStyle"].as_str().unwrap_or("compact");
    let rows: Vec<Vec<&str>> = tabs
        .iter()
        .map(|t| {
            vec![
                t["id"].as_str().unwrap_or_default(),
                if t["shown"] == true {
                    "shown"
                } else {
                    "hidden"
                },
                if t["fixed"] == true { "always" } else { "" },
            ]
        })
        .collect();
    let mut lines = crate::cli::columns::columns(&rows);
    lines.push(format!("style: {style}"));
    let data = json!({"tabs": tabs, "style": style});
    Some(crate::cli::output::say_data(
        call.json,
        &data,
        &lines.join("\n"),
    ))
}

/// Sessions and Projects, then the optional tabs in `sidebar.tabs`' order (an unknown or repeated
/// id dropped) and a missing one after them, Logs shown as `logs.cloudTab` says.
fn tabs(config: &Value) -> Vec<Value> {
    let stored = config["sidebar"]["tabs"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut listed: Vec<(String, bool)> = Vec::new();
    for tab in &stored {
        // SidebarSettingsSchema has checked each stored tab.
        let id = tab["id"].as_str().unwrap_or_default();
        let shown = tab["shown"] == true;
        if OPTIONAL.contains(&id) && !listed.iter().any(|(l, _)| l == id) {
            listed.push((id.to_owned(), shown));
        }
    }
    for id in OPTIONAL {
        if !listed.iter().any(|(l, _)| l == id) {
            let shown = id != "logs" || config["logs"]["cloudTab"].as_bool().unwrap_or(true);
            listed.push((id.to_owned(), shown));
        }
    }
    let tab = |id: &str, shown: bool, fixed: bool| json!({"id": id, "label": label(id), "shown": shown, "fixed": fixed});
    let mut all = vec![tab("sessions", true, true), tab("projects", true, true)];
    all.extend(listed.iter().map(|(id, shown)| tab(id, *shown, false)));
    all
}

/// `stored`: the `sidebar.tabs` value `tabs` stand for, the optional ones in order.
fn stored(tabs: &[Value]) -> Vec<Value> {
    tabs.iter()
        .filter(|t| t["fixed"] != true)
        .map(|t| json!({"id": t["id"], "shown": t["shown"]}))
        .collect()
}

/// `optionalTab`: a usage error for a fixed or unknown tab.
fn optional_tab(tabs: &[Value], id: &str) -> Result<(), Failure> {
    let Some(tab) = tabs.iter().find(|t| t["id"] == id) else {
        let optional: Vec<&str> = tabs
            .iter()
            .filter(|t| t["fixed"] != true)
            .filter_map(|t| t["id"].as_str())
            .collect();
        let message = format!(
            "no sidebar tab {id}; the optional ones are {}",
            optional.join(", ")
        );
        return Err(Failure::new("usage", message));
    };
    if tab["fixed"] == true {
        let label = tab["label"].as_str().unwrap_or_default();
        return Err(Failure::new(
            "usage",
            format!("{label} always shows, first"),
        ));
    }
    Ok(())
}

/// `withTabShown`.
fn with_shown(tabs: &[Value], id: &str, shown: bool) -> Result<Vec<Value>, Failure> {
    optional_tab(tabs, id)?;
    let mut tabs = tabs.to_vec();
    for t in tabs.iter_mut().filter(|t| t["id"] == id) {
        t["shown"] = json!(shown);
    }
    Ok(stored(&tabs))
}

/// `withTabOrder`: the optional tabs in `order`, one it leaves out keeping its place after.
fn with_order(tabs: &[Value], order: &[&str]) -> Result<Vec<Value>, Failure> {
    for id in order {
        optional_tab(tabs, id)?;
    }
    let rank = |t: &Value| {
        let id = t["id"].as_str().unwrap_or_default();
        order.iter().position(|o| *o == id).unwrap_or(order.len())
    };
    let mut tabs = tabs.to_vec();
    tabs.sort_by_key(rank);
    Ok(stored(&tabs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_keeps_the_optional_tabs_in_order() {
        let tabs = tabs(&json!({}));
        let ids = |v: Vec<Value>| v.iter().map(|t| t["id"].clone()).collect::<Vec<_>>();
        assert_eq!(
            ids(with_order(&tabs, &["logs"]).unwrap()),
            [json!("logs"), json!("reviews")]
        );
        assert_eq!(
            with_shown(&tabs, "reviews", false).unwrap()[0]["shown"],
            false
        );
        assert_eq!(
            with_shown(&tabs, "sessions", false).unwrap_err().message,
            "Sessions always shows, first"
        );
        assert_eq!(
            with_order(&tabs, &[""]).unwrap_err().message,
            "no sidebar tab ; the optional ones are reviews, logs"
        );
    }
}
