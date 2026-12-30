//! `mesa share read`: a share as whoever got it reads it, whole or in short.

use std::process::ExitCode;

use super::received;
use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::sessions::share::seal::bundle;

/// Opened from a sealed file or by its link.
pub(in crate::sessions::share) fn read(call: &Call) -> Result<ExitCode, ExitCode> {
    let bundle = super::open::opened(call).map_err(|failure| failure.answer(call.json))?;
    if bundle["kind"] == "apiRequest" {
        return Ok(say_data(
            call.json,
            &bundle,
            &bundle["template"].to_string(),
        ));
    }
    if call.values.given("summary") {
        let mut said = received::summary(&bundle);
        let here = super::continues::summary(call, &bundle);
        let here = here.map_err(|failure| failure.answer(call.json))?;
        for (key, value) in here.as_object().into_iter().flatten() {
            said[key] = value.clone();
        }
        let text = |k: &str| said[k].as_str().unwrap_or("unknown").to_owned();
        let files = bundle::files(&bundle);
        let mut line = format!(
            "{}\n{}, {}: {} turns, {files} files\n{}",
            text("title"),
            text("project"),
            text("agent"),
            said["turns"],
            match said["matches"][0].as_str() {
                Some(own) => format!(
                    "Its project here is {}",
                    crate::sessions::record::store::project_label(own)
                ),
                None => "This Mac does not have its project".to_owned(),
            }
        );
        if let Some(n) = said["crewCount"].as_u64() {
            line.push_str(&format!("\nCrew: {n} more sessions, for context only"));
        }
        return Ok(say_data(call.json, &said, &line));
    }
    let text = super::markdown::of(&bundle);
    Ok(say_data(call.json, &bundle, text.trim_end()))
}
