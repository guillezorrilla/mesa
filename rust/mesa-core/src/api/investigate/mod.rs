//! Investigate an exchange with an agent: what it may see, what it is asked, what it proposes.
//! Nothing here sends a request, starts a session or saves anything.
mod coverage;
mod finding;
mod prompt;
mod proposal;
mod sanitize;
mod source;

use serde::Deserialize;
use serde_json::{Value, json};

use super::{Request, Response};
use crate::cli::output::Failure;
use crate::decisions::guardrail::patterns::secret_in;
use crate::git::command::{git, said};
use crate::shared::hash::sha256;
pub use prompt::Kind;
pub use proposal::read as proposal;
pub(super) use sanitize::{identifier, parameter, parts};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ask {
    pub kind: Kind,
    /// Absent for a preview of the attachments alone.
    pub question: Option<String>,
    /// What an earlier answer found, for the session that fixes it.
    answer: Option<String>,
    /// Previously sent in this conversation. Never copied into the prompt.
    #[serde(default)]
    known: Vec<Attachment>,
    /// The local version behind the known project. Never include the edits fingerprint in a prompt.
    known_revision: Option<String>,
    pub request: Option<Request>,
    sent: Option<Sent>,
    contract: Option<String>,
    pub response: Option<Response>,
    /// Why no response came.
    pub error: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Sent {
    method: String,
    route: Option<String>,
    input_bytes: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Attachment {
    kind: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reply {
    pub reply: String,
    pub request: Option<Request>,
}

/// The project's code an answer is about.
pub struct Code {
    project: String,
    root: String,
    branch: Option<String>,
    revision: Option<String>,
    /// A print of the uncommitted changes, `clean` without any; none when git could not say.
    edits: Option<String>,
    changed: Option<usize>,
}

impl Code {
    pub fn at(project: &str, root: &str) -> Result<Self, Failure> {
        let args = [
            "-c",
            "core.fsmonitor=false",
            "status",
            "--porcelain",
            "--untracked-files=normal",
        ];
        let status = git(root, &args).and_then(Result::ok);
        let edits = status.as_deref().and_then(|status| edits(root, status));
        Ok(Self {
            project: project.to_owned(),
            root: root.to_owned(),
            branch: said(root, &["branch", "--show-current"])?,
            revision: said(root, &["rev-parse", "--verify", "--quiet", "HEAD"])?,
            edits,
            changed: status.map(|text| text.lines().count()),
        })
    }

    /// What an answer is about: the commit, `+`, and `clean`, a print of uncommitted changes, or
    /// `unverified`, which no later look matches.
    pub fn version(&self) -> Option<String> {
        let revision = self.revision.as_deref()?;
        let edits = self.edits.as_deref().unwrap_or("unverified");
        Some(format!("{revision}+{edits}"))
    }

    /// Whether the code moved since `asked`. A bare commit says nothing of uncommitted changes.
    pub fn moved(&self, asked: &str) -> bool {
        if asked.contains('+') {
            self.edits.is_none() || self.version().as_deref() != Some(asked)
        } else {
            self.revision.as_deref() != Some(asked)
        }
    }

    fn text(&self) -> String {
        format!(
            "Project: {}\nBranch: {}\nRevision: {}\nUncommitted files: {}",
            self.project,
            self.branch.as_deref().unwrap_or("detached"),
            self.revision.as_deref().unwrap_or("no commits"),
            self.changed
                .map_or("unknown".into(), |count| count.to_string())
        )
    }
}

/// A print of the uncommitted changes `status` lists, none when any of them cannot be read.
fn edits(root: &str, status: &str) -> Option<String> {
    if status.trim().is_empty() {
        return Some("clean".into());
    }
    let args = [
        "-c",
        "core.fsmonitor=false",
        "diff",
        "--no-ext-diff",
        "HEAD",
    ];
    let diff = git(root, &args)?.ok()?;
    let new = untracked(root)?;
    Some(sha256(format!("{status}\n{diff}\n{new}").as_bytes())[..12].to_owned())
}

/// Each untracked file with its size and time of change, never opened: it can be large or a pipe.
fn untracked(root: &str) -> Option<String> {
    let args = ["ls-files", "--others", "--exclude-standard", "-z"];
    let files = git(root, &args)?.ok()?;
    files
        .split_terminator('\0')
        .map(|name| {
            let file = std::fs::symlink_metadata(std::path::Path::new(root).join(name)).ok()?;
            Some(format!(
                "{name:?} {} {:?}\n",
                file.len(),
                file.modified().ok()?
            ))
        })
        .collect()
}

/// The exact sanitized attachments, and the exact prompt once there is a question.
pub fn ask(ask: &Ask, code: Option<&Code>) -> Result<Value, Failure> {
    if ask.kind == Kind::Fix && code.is_none() {
        return Err(Failure::usage("Choose the project whose code to fix."));
    }
    let mut attached = Vec::new();
    if let Some(sent) = &ask.sent {
        attached.push(("request", sanitize::sent(sent)));
    } else if let Some(request) = &ask.request {
        attached.push(("request", sanitize::request(request, ask.response.as_ref())));
    }
    if let Some(response) = &ask.response {
        attached.push((
            "response",
            sanitize::response(response, ask.error.as_deref()),
        ));
    } else if let Some(error) = &ask.error {
        attached.push(("response", sanitize::error(error)));
    }
    let coverage = code.and_then(|code| coverage::find(ask, code));
    if let Some(code) = code {
        let mut text = code.text();
        if let Some(report) = &coverage {
            text.push('\n');
            text.push_str(&report.summary());
        }
        attached.push(("project", text));
    }
    if let Some(answer) = &ask.answer {
        // Nobody can edit an answer, so a line that looks like a secret must not refuse it all.
        let lines = answer.lines().map(|line| match secret_in(line.as_bytes()) {
            Some(_) => "[A line that looked like a secret was left out]",
            None => line,
        });
        attached.push(("answer", lines.collect::<Vec<_>>().join("\n")));
    }
    let clean = |text: &str| secret_in(text.as_bytes()).is_none();
    let clean_attachments = attached.iter().all(|(_, text)| clean(text));
    let mut unchanged = Vec::new();
    // A dirty checkout can change without changing the displayed revision or file count.
    let same_code = code.is_some_and(|code| match ask.known_revision.as_deref() {
        Some(version) => version.contains('+') && !code.moved(version),
        None => code.edits.as_deref() == Some("clean") && code.revision.is_some(),
    });
    attached.retain(|(kind, text)| {
        if *kind == "project" && !same_code {
            return true;
        }
        if ask
            .known
            .iter()
            .rev()
            .find(|a| a.kind == *kind)
            .is_some_and(|a| a.text == *text)
        {
            unchanged.push(*kind);
            return false;
        }
        true
    });
    let finding = finding::of(ask.response.as_ref(), ask.error.as_deref());
    let prompt = match ask.question.as_deref().map(str::trim) {
        Some("") => return Err(Failure::usage("Write a question first.")),
        Some(question) => Some(prompt::text(
            ask.kind,
            question,
            finding.as_ref(),
            &attached,
            &unchanged,
        )),
        None => None,
    };
    if !clean_attachments || !prompt.as_deref().is_none_or(clean) {
        return Err(Failure::usage(
            "This message holds a secret. Remove it before asking.",
        ));
    }
    Ok(json!({
        "attachments": attached
            .iter()
            .map(|(kind, text)| json!({"kind": kind, "text": text}))
            .collect::<Vec<_>>(),
        "finding": finding,
        "coverage": coverage,
        "suggestion": prompt::suggestion(ask.kind, finding.as_ref()),
        "revision": code.and_then(Code::version),
        "prompt": prompt,
    }))
}
