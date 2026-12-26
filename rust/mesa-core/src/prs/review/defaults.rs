//! `mesa prs defaults`: what a project's reviews usually do with their comments (CONTEXT.md, Usual
//! review choice), kept beside its ticket defaults in the profile's tickets.yaml and followed by
//! `mesa prs start`. Never in mesa.yaml: a repository must not choose to post in a person's name.
//! It says the score a finding needs too, which is Mesa's and the same for every project.

use std::process::ExitCode;

use serde_json::{Map, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};
use crate::prs::drafts::input::DRAFT_BAR;
use crate::tickets::views;

/// What a review does with its comments: leaves them as my Pending drafts, or posts them.
pub const MODES: [&str; 2] = ["drafts", "post"];

/// The project's usual choice, drafts until it has one.
pub fn usual(call: &Call, project: &str) -> Result<&'static str, Failure> {
    let tickets = views::loaded(call)?;
    let own = &tickets["defaults"][project]["review"];
    Ok(MODES.into_iter().find(|m| own == m).unwrap_or(MODES[0]))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(command(call).unwrap_or_else(|code| code))
}

fn command(call: &Call) -> Result<ExitCode, ExitCode> {
    let refused = |failure: Failure| failure.answer(call.json);
    let project = call.arg("project");
    crate::projects::registry::open_project(call, project)?;
    if let Some(mode) = call.values.value("review") {
        if !MODES.contains(&mode) {
            return Err(usage_error(call.json, "--review is drafts or post"));
        }
        let what = "choose how reviews are left; a person does";
        crate::prs::reach::guard::not_in_a_review(call, what).map_err(refused)?;
        let change = Map::from_iter([("review".to_owned(), json!(mode))]);
        views::set_defaults(call, project, &change)?;
    }
    let review = usual(call, project).map_err(refused)?;
    let text = match review {
        "post" => format!("Reviews of {project} usually post their comments"),
        _ => format!("Reviews of {project} usually leave drafts"),
    };
    Ok(say_data(
        call.json,
        &json!({"review": review, "bar": DRAFT_BAR as i64}),
        &text,
    ))
}
