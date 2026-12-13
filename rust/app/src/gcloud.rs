//! The person's own `gcloud` (logs/gcloud.ts), the one way Cloud Logs reaches Google: a call's
//! outcome, what a failure means (`gcloudError`), gcloud's JSON lists, and the commands whose
//! first step runs it with no gcloud on PATH.

use std::process::ExitCode;
use std::time::Instant;

use serde_json::{Value, json};

use crate::dispatch::Call;

const INSTALL_URL: &str = "https://cloud.google.com/sdk/docs/install";
/// `GCLOUD_TIMEOUT_MS`, in seconds.
pub const TIMEOUT: u64 = 30;
/// gcloud-actions.ts `LOGIN_COMMAND`.
pub const LOGIN_COMMAND: &str = "gcloud auth login";

/// A failed run, as lib/process.ts' runner reports it.
pub enum Fail {
    Missing,
    Timeout,
    /// `detail` (stderr, else stdout, else execFile's message) and `output` (stdout and stderr).
    Failed {
        detail: String,
        output: String,
    },
}

/// A core error: its code, message and details.
pub type Error = (&'static str, String, Option<Value>);

/// `run('gcloud', args, seconds)`: stdout, or how it failed; `None` where the runner's outcome is
/// unsure here (a run that ended early with no UTF-8 output).
pub fn run(args: &[&str], seconds: u64) -> Option<Result<String, Fail>> {
    if !crate::which::on_path("gcloud") {
        return Some(Err(Fail::Missing));
    }
    let start = Instant::now();
    let Some(ran) = crate::process::run("gcloud", args, seconds) else {
        return (start.elapsed().as_secs() >= seconds).then_some(Err(Fail::Timeout));
    };
    if ran.ok {
        return Some(Ok(ran.stdout));
    }
    let detail = match ran.detail() {
        Some(d) => d.to_owned(),
        None => format!("Command failed: gcloud {}", args.join(" "))
            .trim()
            .to_owned(),
    };
    let output: Vec<&str> = [ran.stdout.as_str(), ran.stderr.as_str()]
        .into_iter()
        .filter(|t| !crate::schema::js_trim(t).is_empty())
        .collect();
    Some(Err(Fail::Failed {
        detail,
        output: output.join("\n"),
    }))
}

/// `gcloud(run, project, args)`: stdout, or its `gcloudError`.
pub fn gcloud(project: &str, args: &[&str]) -> Option<Result<String, Error>> {
    Some(run(args, TIMEOUT)?.map_err(|f| error(&f, project)))
}

/// `gcloudWords`: gcloud's first ERROR line without the command it names.
pub fn words(said: &str) -> String {
    let line = said
        .split('\n')
        .find(|l| l.starts_with("ERROR"))
        .unwrap_or_else(|| {
            crate::schema::js_trim(said)
                .split('\n')
                .next()
                .unwrap_or("")
        });
    let mut rest = line;
    if let Some(after) = rest.strip_prefix("ERROR:") {
        rest = after.trim_start_matches(crate::schema::is_js_space);
        if let Some(group) = rest.strip_prefix('(')
            && let Some(close) = group.find(')')
            && close > 0
            && group[..close]
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        {
            rest = group[close + 1..].trim_start_matches(crate::schema::is_js_space);
        }
    }
    crate::schema::js_trim(rest).to_owned()
}

/// `signInProblem`: Google asks to sign in again, the sign-in could not refresh, or none.
fn sign_in(said: &str) -> Option<(&'static str, String)> {
    let low = said.to_ascii_lowercase();
    if low.contains("reauthenticat") {
        let message = "Google asks you to sign in to gcloud again, which a read in the background cannot answer: sign in to Google Cloud";
        return Some(("reauth", message.into()));
    }
    if low.contains("problem refreshing") || low.contains("invalid_grant") {
        let message = format!(
            "gcloud could not refresh its sign-in ({}): sign in to Google Cloud again",
            words(said)
        );
        return Some(("refresh_failed", message));
    }
    let signed_out = ["active account", "credentialed accounts", "auth login"]
        .iter()
        .any(|w| low.contains(w))
        || ["load", "find"].iter().any(|v| {
            low.contains(&format!("could not {v} credentials"))
                || low.contains(&format!("could not {v} the default credentials"))
        });
    signed_out.then(|| {
        let message = "gcloud has no signed-in account: sign in to Google Cloud";
        ("signed_out", message.into())
    })
}

/// `gcloudError`: what a failed gcloud call means, with its fix.
pub fn error(fail: &Fail, project: &str) -> Error {
    let (detail, output) = match fail {
        Fail::Missing => {
            let message = format!(
                "gcloud is not installed: install the Google Cloud CLI ({INSTALL_URL}), then run gcloud auth login"
            );
            let details = json!({"reason": "gcloud_missing", "fix": INSTALL_URL});
            return ("not_found", message, Some(details));
        }
        Fail::Timeout => {
            let message = format!("gcloud took over {TIMEOUT} s; try a shorter time range");
            return ("timeout", message, None);
        }
        Fail::Failed { detail, output } => (detail, output),
    };
    let said = if output.is_empty() { detail } else { output };
    let denied = || {
        let message = format!(
            "the signed-in gcloud account cannot read the logs of {project}: run gcloud auth login with an account that has Logs Viewer on it, or fix logs.gcp.projects"
        );
        let details =
            json!({"reason": "permission_denied", "fix": LOGIN_COMMAND, "action": "login"});
        ("invalid_config", message, Some(details))
    };
    if said.contains("PERMISSION_DENIED") || said.contains("USER_PROJECT_DENIED") {
        return denied();
    }
    if let Some((reason, message)) = sign_in(said) {
        let details = json!({"reason": reason, "fix": LOGIN_COMMAND, "action": "login"});
        return ("invalid_config", message, Some(details));
    }
    let low = said.to_ascii_lowercase();
    if low.contains("not found or deleted") || low.contains("permission") {
        return denied();
    }
    ("internal", format!("gcloud failed: {}", words(said)), None)
}

/// `jsonList`: gcloud's JSON list, or core's internal error for output that is none.
pub fn json_list(out: &str) -> Option<Result<Vec<Value>, Error>> {
    let text = crate::schema::js_trim(out);
    let raw = if text.is_empty() {
        Some(json!([]))
    } else {
        crate::js_json::parse(out)?
    };
    Some(match raw {
        Some(Value::Array(rows)) => Ok(rows),
        _ => Err(("internal", "gcloud printed no JSON list".into(), None)),
    })
}

/// A core error as the answer.
pub fn fail(call: &Call, (code, message, details): Error) -> ExitCode {
    crate::output::fail_with(call.json, code, &message, details)
}

/// Commands whose first step runs gcloud, with none on PATH: core's `gcloudError` for a missing one.
pub fn answer(call: &Call) -> Option<ExitCode> {
    match call.name.as_str() {
        "logs views import-metrics" if call.values.value("project").is_some() => {}
        _ => return None,
    }
    if crate::which::on_path("gcloud") {
        return None;
    }
    Some(fail(call, error(&Fail::Missing, "")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gcloud_words_and_errors() {
        assert_eq!(words("x\nERROR: (gcloud.a-b.c) boom \n"), "boom");
        assert_eq!(words("  first\nsecond"), "first");
        assert_eq!(words("ERROR:   () no group"), "() no group");
        let failed = |said: &str| Fail::Failed {
            detail: said.into(),
            output: String::new(),
        };
        assert_eq!(error(&failed("PERMISSION_DENIED"), "p").0, "invalid_config");
        assert_eq!(
            error(&failed("could not find the default credentials"), "p")
                .2
                .unwrap()["reason"],
            "signed_out"
        );
        assert_eq!(error(&failed("weird"), "p").1, "gcloud failed: weird");
    }
}
