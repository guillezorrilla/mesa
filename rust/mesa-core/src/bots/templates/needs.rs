//! What a template needs on a project, and whether it is there: a forge CLI that is signed in, a
//! Tracker with a followed view, Slack.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::prs::reach::provider;
use crate::sources::fetch::Sources;

/// The state of `need` for a bot on `project`: what it is called, whether it is `ready`, and when it is not
/// `why` and the `fix`, with the command that does it.
fn state(call: &Call, need: &str, project: Option<&str>) -> Value {
    let missing = |label: &str, why: &str, fix: &str| json!({"need": need, "label": label, "ready": false, "why": why, "fix": fix});
    let ready = |label: &str| json!({"need": need, "label": label, "ready": true});
    let generic = match need {
        "forge" => "GitHub or Bitbucket",
        "tracker" => "Tracker",
        // shortcut: Mesa has no Slack connection yet; ask for its state here once it does (#1309).
        _ => {
            let fix = "Mesa has no Slack connection yet";
            return missing("Slack", "Slack is not connected", fix);
        }
    };
    let chat = project;
    let saved = call
        .values
        .value("view")
        .filter(|_| need == "tracker")
        .map(|v| format!("view: {v}"));
    let Some(project) = saved.as_deref().or(project) else {
        return missing(generic, "it works on a project", "pick one with --project");
    };
    if need == "forge" {
        return match crate::prs::reach::reach(call, project) {
            Some(Ok(at)) => {
                let probe = provider::probe(at.provider);
                let label = match at.provider {
                    "github" => "GitHub",
                    _ => "Bitbucket",
                };
                if probe["state"] == "ready" {
                    return ready(label);
                }
                let row = crate::prs::setup::setup_row(project, Some((at.provider, &probe)));
                let why = match probe["state"].as_str() {
                    Some("missing") => format!("{} is not installed", at.cli()),
                    Some("unauthenticated") => format!("{} is not signed in", at.cli()),
                    _ => format!("{} does not answer", at.cli()),
                };
                let fix = format!("run {}", row["next"].as_str().unwrap_or_default());
                missing(label, &why, &fix)
            }
            Some(Err(failure)) => {
                let fix = "give it an origin on GitHub or Bitbucket, then run mesa prs setup";
                missing(generic, &failure.message, fix)
            }
            None => missing(generic, "its origin does not read", "run mesa prs setup"),
        };
    }
    let tickets = match crate::tickets::views::loaded(call) {
        Ok(tickets) => tickets,
        Err(failure) => return missing(generic, &failure.message, "see mesa tickets views"),
    };
    let Some(src) = Sources::of(call) else {
        return missing(generic, "the Tracker does not read", "see mesa sources");
    };
    match crate::automations::triggers::trackers::connected(&src, &tickets, project) {
        Ok((tracker, _)) => {
            let mut need = ready(crate::tickets::views::provider_name(&tracker));
            if let Some(project) = chat {
                let (_, views) = crate::tickets::views::read_views(&tickets, project);
                need["views"] = json!(views.iter().map(|v| &v["name"]).collect::<Vec<_>>());
            }
            need
        }
        Err(state) => {
            let label = state["provider"].as_str();
            let label = label.map_or(generic, crate::tickets::views::provider_name);
            let fix = match state["connect"].as_str() {
                Some(source) => format!("run mesa sources connect {source}"),
                None => "follow a ticket view with mesa tickets follow".to_owned(),
            };
            let why = state["reason"].as_str().unwrap_or_default();
            // The fix says it.
            let why = why.trim_end_matches("; see mesa tickets follow");
            let mut need = missing(label, why, &fix);
            if let Some(source) = state.get("connect") {
                need["connect"] = source.clone();
            }
            need
        }
    }
}

/// The states of what templates need on the projects of one bot, each looked up once.
pub(crate) struct Needs<'a> {
    call: &'a Call,
    project: Option<&'a str>,
    others: Vec<&'a str>,
    known: Vec<Value>,
}

impl<'a> Needs<'a> {
    pub fn on(call: &'a Call, project: Option<&'a str>) -> Needs<'a> {
        let project = project.filter(|p| !p.is_empty());
        Needs {
            call,
            project,
            others: Vec::new(),
            known: Vec::new(),
        }
    }

    /// The same for a bot that works on `others` too: each need is there once it is on all of them.
    pub fn and(mut self, others: Vec<&'a str>) -> Needs<'a> {
        self.others = others;
        self
    }

    fn state(&self, need: &str) -> Value {
        let main = state(self.call, need, self.project);
        if main["ready"] != true {
            return main;
        }
        let mut others = self.others.iter().map(|project| {
            let mut state = state(self.call, need, Some(project));
            if let Some(why) = state["why"].as_str() {
                state["why"] = json!(format!("on {project}, {why}"));
            }
            state
        });
        others.find(|state| state["ready"] != true).unwrap_or(main)
    }

    /// The state of each need of `template`.
    pub fn of(&mut self, template: &Value) -> Vec<Value> {
        let needs = template["needs"].as_array().into_iter().flatten();
        needs
            .filter_map(Value::as_str)
            .map(|need| {
                if let Some(known) = self.known.iter().find(|k| k["need"] == need) {
                    return known.clone();
                }
                let state = self.state(need);
                self.known.push(state.clone());
                state
            })
            .collect()
    }
}

/// Those of `needs` that are not there.
pub(crate) fn missing(needs: &[Value]) -> Vec<&Value> {
    needs.iter().filter(|need| need["ready"] != true).collect()
}

/// `need`, one that is missing, as a sentence says it.
pub(crate) fn said(need: &Value) -> String {
    let text = |key: &str| need[key].as_str().unwrap_or_default();
    format!("{}: {} ({})", text("label"), text("why"), text("fix"))
}
