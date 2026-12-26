//! What changed on a ticket, and who changed it when (`mesa tickets activity`): each tracker's own
//! history in one shape, newest first, a page at a time. Its texts are the tracker's, so each is one
//! plain line.

mod clickup;
mod github;
mod jira;
mod linear;

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::text::untrusted::short;
use crate::sources::fetch::{Got, Sources};
use crate::tickets::jira::got;
use crate::tickets::service::or_fail;

/// How many entries of a tracker's history one page asks for.
const PAGE: u64 = 50;
/// How many pages with nothing to show are passed over in one read.
const PASSED: usize = 5;

/// One thing that changed. `text` says it, after the name of who did it.
struct Change {
    kind: &'static str,
    from: Option<String>,
    to: Option<String>,
    text: String,
    /// What `text` ends in: the title and web address of a pull request, an issue or a document.
    link: Option<(String, String)>,
}

/// Changes, newest first, and the `--after` of the older ones.
#[derive(Default)]
struct Page {
    changes: Vec<Value>,
    next: Option<String>,
    note: Option<&'static str>,
}

/// A tracker's text as one short line; none when it is empty, or data and no words.
fn plain(text: &Value) -> Option<String> {
    let text = text.as_str()?.trim();
    let data = text.starts_with(['{', '[']) && serde_json::from_str::<Value>(text).is_ok();
    short(text, 120).filter(|line| !data && !line.is_empty())
}

fn said(kind: &'static str, text: impl Into<String>) -> Change {
    Change {
        kind,
        from: None,
        to: None,
        text: text.into(),
        link: None,
    }
}

/// The field `name` went from one value to another.
fn field(kind: &'static str, name: &str, from: Option<String>, to: Option<String>) -> Change {
    let text = match (&from, &to) {
        (Some(from), Some(to)) => format!("changed the {name} from {from} to {to}"),
        (None, Some(to)) => format!("set the {name} to {to}"),
        (Some(from), None) => format!("cleared the {name}, which was {from}"),
        (None, None) => format!("changed the {name}"),
    };
    Change {
        from,
        to,
        ..said(kind, text)
    }
}

fn status(from: Option<String>, to: Option<String>) -> Change {
    let text = match (&from, &to) {
        (Some(from), Some(to)) => format!("moved it from {from} to {to}"),
        (None, Some(to)) => format!("moved it to {to}"),
        _ => "changed the status".to_owned(),
    };
    Change {
        from,
        to,
        ..said("status", text)
    }
}

fn assignee(from: Option<String>, to: Option<String>) -> Change {
    let text = match (&from, &to) {
        (Some(from), Some(to)) => format!("reassigned it from {from} to {to}"),
        (None, Some(to)) => format!("assigned it to {to}"),
        (Some(from), None) => format!("unassigned {from}"),
        (None, None) => "changed the assignee".to_owned(),
    };
    Change {
        from,
        to,
        ..said("assignee", text)
    }
}

/// Labels taken off and put on; none when neither.
fn labels(removed: &[String], added: &[String]) -> Option<Change> {
    let named = |did: &str, all: &[String]| {
        let s = if all.len() == 1 { "" } else { "s" };
        (!all.is_empty()).then(|| format!("{did} the label{s} {}", all.join(", ")))
    };
    let parts = [named("added", added), named("removed", removed)];
    let text = parts
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" and ");
    let list = |all: &[String]| (!all.is_empty()).then(|| all.join(", "));
    (!text.is_empty()).then(|| Change {
        from: list(removed),
        to: list(added),
        ..said("labels", text)
    })
}

/// `text`, ending in a link where `url` is one a browser opens, else in its title alone.
fn linked(text: &str, title: &Value, url: &Value) -> Option<Change> {
    let title = plain(title)?;
    let clean = |u: &&str| !u.contains(|c: char| c.is_control() || c.is_whitespace());
    let web = url
        .as_str()
        .filter(|u| u.starts_with("https://"))
        .filter(clean);
    Some(match web {
        Some(url) => Change {
            link: Some((title, url.to_owned())),
            ..said("link", text)
        },
        None => said("link", format!("{text} {title}")),
    })
}

impl Page {
    /// What `by` changed at once, `at` in ms; none said by a tracker that does not tell who.
    fn add(&mut self, id: &str, at: i64, by: Option<String>, changes: Vec<Change>) {
        let at = crate::shared::state::iso(at);
        for (n, change) in changes.into_iter().enumerate() {
            let mut row = json!({"id": format!("{id}.{n}"), "at": at, "by": by,
                "kind": change.kind, "from": change.from, "to": change.to, "text": change.text});
            if let Some((title, url)) = change.link {
                row["link"] = json!({"title": title, "url": url});
            }
            self.changes.push(row);
        }
    }
}

/// `--after` as the number a page's `next` gave.
fn number(after: &str) -> Result<u64, Failure> {
    let read = after.parse().ok().filter(|n| *n > 0);
    read.ok_or_else(|| Failure::usage("--after takes the next that mesa tickets activity gave"))
}

/// The page of `key`'s history before `after`, or its newest.
fn page(
    src: &Sources,
    provider: &str,
    key: &str,
    at: Option<&str>,
    after: Option<&str>,
) -> Got<Page> {
    match provider {
        "jira" => jira::page(src, key, at, after),
        "github" => github::page(src, key, after),
        "linear" => linear::page(src, key, after),
        _ => clickup::page(src, key, at, after),
    }
}

/// A page with something in it, passing over some that hold only what Mesa leaves out.
fn read(
    src: &Sources,
    provider: &str,
    key: &str,
    at: Option<&str>,
    after: Option<&str>,
) -> Got<Page> {
    let mut found = got!(page(src, provider, key, at, after));
    for _ in 0..PASSED {
        let Some(next) = found.next.clone().filter(|_| found.changes.is_empty()) else {
            break;
        };
        found = got!(page(src, provider, key, at, Some(&next)));
    }
    Some(Ok(found))
}

/// `tickets activity` on ticket `key` of `provider`.
pub fn answer(call: &Call, src: &Sources, provider: &str, key: &str) -> Option<ExitCode> {
    let (at, after) = (call.values.value("site"), call.values.value("after"));
    let found = or_fail!(call.json, read(src, provider, key, at, after));
    let id = format!("{provider}:{key}");
    let mut data = json!({"key": key, "id": id, "provider": provider,
        "changes": found.changes, "next": found.next});
    if let Some(note) = found.note {
        data["note"] = json!(note);
    }
    Some(say_data(call.json, &data, &text(&data, at)))
}

/// A line for each change, then what else there is to know.
fn text(data: &Value, site: Option<&str>) -> String {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let line = |c: &Value| {
        let link = &c["link"];
        let parts = [&c["at"], &c["by"], &c["text"], &link["title"], &link["url"]];
        let parts: Vec<String> = parts.map(s).into_iter().filter(|p| !p.is_empty()).collect();
        parts.join(" ")
    };
    let mut lines: Vec<String> = data["changes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(line)
        .collect();
    if lines.is_empty() && data["note"].is_null() {
        lines.push("No activity to show.".to_owned());
    }
    lines.extend(data["note"].as_str().map(str::to_owned));
    if let Some(next) = data["next"].as_str() {
        let site = site.map(|s| format!(" --site {s}")).unwrap_or_default();
        lines.push(format!(
            "Older: mesa tickets activity {}{site} --after {next}",
            s(&data["id"])
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trackers_text_is_one_plain_line_and_never_data() {
        assert_eq!(plain(&json!("a\n b")).as_deref(), Some("a b"));
        assert_eq!(
            plain(&json!("[late] tides")).as_deref(),
            Some("[late] tides")
        );
        for none in [json!(null), json!(" "), json!(r#"{"a":1}"#), json!("[1]")] {
            assert_eq!(plain(&none), None, "{none}");
        }
    }

    #[test]
    fn a_link_opens_only_on_the_web() {
        let of = |url: &str| linked("linked", &json!("Tides"), &json!(url)).unwrap();
        assert!(of("https://example.com/1").link.is_some());
        for url in ["javascript:alert(1)", "https://example.com/\u{1b}[2J"] {
            let not = of(url);
            assert!(not.link.is_none() && not.text == "linked Tides");
        }
    }
}
