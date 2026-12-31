//! Turn a finished run report into a file a CI server or a browser reads. Adds nothing to it.
use crate::cli::output::Failure;
use serde::Deserialize;
use std::fmt::Write;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    state: String,
    planned: usize,
    failed: usize,
    steps: Vec<Step>,
    load: Option<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Step {
    row: usize,
    request_index: usize,
    status: Option<u16>,
    elapsed_ms: Option<u64>,
    passed: bool,
    #[serde(default)]
    skipped: bool,
    error: Option<String>,
    outcomes: Vec<Outcome>,
}

#[derive(Deserialize)]
struct Outcome {
    label: String,
    passed: bool,
}

fn escaped(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .fold(String::new(), |mut out, c| {
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                c => out.push(c),
            }
            out
        })
}

impl Step {
    fn problems(&self) -> String {
        let failed = self.outcomes.iter().filter(|o| !o.passed);
        self.error
            .iter()
            .map(|error| format!("Stopped by {error}"))
            .chain(failed.map(|o| o.label.clone()))
            .collect::<Vec<_>>()
            .join("; ")
    }
}

fn junit(report: &Report) -> String {
    let left = report.planned.saturating_sub(report.steps.len());
    let skipped = left + report.steps.iter().filter(|s| s.skipped).count();
    let time: u64 = report.steps.iter().filter_map(|s| s.elapsed_ms).sum();
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites>\n<testsuite name=\"Mesa API run\" tests=\"{}\" failures=\"{}\" errors=\"0\" skipped=\"{skipped}\" time=\"{}.{:03}\">\n",
        report.planned,
        report.failed,
        time / 1000,
        time % 1000
    );
    for step in &report.steps {
        let ms = step.elapsed_ms.unwrap_or_default();
        write!(
            out,
            "<testcase classname=\"Row {}\" name=\"Request {}\" time=\"{}.{:03}\"",
            step.row,
            step.request_index + 1,
            ms / 1000,
            ms % 1000
        )
        .unwrap();
        if step.skipped {
            out.push_str("><skipped/></testcase>\n");
        } else if step.passed {
            out.push_str("/>\n");
        } else {
            writeln!(
                out,
                "><failure message=\"{}\"/></testcase>",
                escaped(&step.problems())
            )
            .unwrap();
        }
    }
    // A run that stopped early must not read as a shorter run that finished.
    for n in 0..left {
        writeln!(
            out,
            "<testcase classname=\"Not run\" name=\"Step {}\"><skipped/></testcase>",
            report.steps.len() + n + 1
        )
        .unwrap();
    }
    out.push_str("</testsuite>\n</testsuites>\n");
    out
}

fn html(report: &Report) -> String {
    let mut out = format!(
        "<!doctype html>\n<html lang=\"en\"><meta charset=\"utf-8\"><title>API run {state}</title>\n<style>body{{font:14px system-ui;margin:2rem;color-scheme:light dark}}table{{border-collapse:collapse}}td,th{{border:1px solid;padding:.4rem .6rem;text-align:left}}</style>\n<h1>API run {state}</h1>\n<p>{} of {} steps ran, {} failed.</p>\n<table><tr><th>Row</th><th>Request</th><th>HTTP</th><th>Time</th><th>Result</th></tr>\n",
        report.steps.len(),
        report.planned,
        report.failed,
        state = escaped(&report.state)
    );
    for step in &report.steps {
        let result = if step.skipped {
            "Skipped by a rule".into()
        } else if step.passed {
            format!("Passed, {} checks", step.outcomes.len())
        } else {
            format!("Failed. {}", escaped(&step.problems()))
        };
        let or_dash = |text: Option<String>| text.unwrap_or("-".into());
        writeln!(
            out,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{result}</td></tr>",
            step.row,
            step.request_index + 1,
            or_dash(step.status.map(|s| s.to_string())),
            or_dash(step.elapsed_ms.map(|ms| format!("{ms} ms"))),
        )
        .unwrap();
    }
    out.push_str("</table></html>\n");
    out
}

pub(in crate::api) fn render(format: &str, input: &str) -> Result<String, Failure> {
    let report: Report = serde_json::from_str(input)
        .map_err(|_| Failure::usage("Pipe the data of one mesa api run result on stdin."))?;
    if report.load.is_some() {
        return Err(Failure::usage(
            "A load run has no steps to list. Read its figures from the JSON report.",
        ));
    }
    // Up to 1000 sends, and for each row the requests its rules passed over.
    if report.planned > 2001 || report.steps.len() > report.planned {
        return Err(Failure::usage("Use a report of up to 1000 steps."));
    }
    match format {
        "junit" => Ok(junit(&report)),
        "html" => Ok(html(&report)),
        _ => Err(Failure::usage("Choose junit or html.")),
    }
}
