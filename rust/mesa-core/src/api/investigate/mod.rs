//! Investigate an exchange with an agent: what it may see, what it is asked, what it proposes.
//! Nothing here sends a request, starts a session or saves anything.
mod coverage;
mod finding;
mod prompt;
mod proposal;
mod sanitize;

use serde::Deserialize;
use serde_json::{Value, json};

use super::{Request, Response};
use crate::cli::output::Failure;
use crate::decisions::guardrail::patterns::secret_in;
use crate::git::command::{git, said};
use crate::shared::hash::sha256;
pub use prompt::Kind;
pub use proposal::read as proposal;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ask {
    pub kind: Kind,
    /// Absent for a preview of the attachments alone.
    pub question: Option<String>,
    /// Previously sent in this conversation. Never copied into the prompt.
    #[serde(default)]
    known: Vec<Attachment>,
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
    /// A print of the uncommitted changes, `clean` without any.
    edits: String,
    changed: usize,
}

impl Code {
    pub fn at(project: &str, root: &str) -> Result<Self, Failure> {
        let status = said(
            root,
            &[
                "-c",
                "core.fsmonitor=false",
                "status",
                "--porcelain",
                "--untracked-files=normal",
            ],
        )?;
        let edits = status.as_ref().map_or("clean".into(), |status| {
            let diff = git(
                root,
                &[
                    "-c",
                    "core.fsmonitor=false",
                    "diff",
                    "--no-ext-diff",
                    "HEAD",
                ],
            );
            let diff = diff.and_then(Result::ok).unwrap_or_default();
            let new = untracked(root);
            sha256(format!("{status}\n{diff}\n{new}").as_bytes())[..12].to_owned()
        });
        Ok(Self {
            project: project.to_owned(),
            root: root.to_owned(),
            branch: said(root, &["branch", "--show-current"])?,
            revision: said(root, &["rev-parse", "--verify", "--quiet", "HEAD"])?,
            edits,
            changed: status.map_or(0, |text| text.lines().count()),
        })
    }

    /// What an answer is about: the commit, `+`, and `clean` or a print of uncommitted changes.
    pub fn version(&self) -> Option<String> {
        let revision = self.revision.as_deref()?;
        Some(format!("{revision}+{}", self.edits))
    }

    /// Whether the code moved since `asked`. A bare commit says nothing of uncommitted changes.
    pub fn moved(&self, asked: &str) -> bool {
        if asked.contains('+') {
            self.version().as_deref() != Some(asked)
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
        )
    }
}

/// Each untracked file with its size and time of change, never opened: it can be large or a pipe.
fn untracked(root: &str) -> String {
    let args = ["ls-files", "--others", "--exclude-standard", "-z"];
    let files = git(root, &args).and_then(Result::ok).unwrap_or_default();
    files
        .split_terminator('\0')
        .map(|name| {
            let seen = std::fs::symlink_metadata(std::path::Path::new(root).join(name)).ok();
            let seen = seen.map(|file| (file.len(), file.modified().ok()));
            format!("{name:?} {seen:?}\n")
        })
        .collect()
}

/// The exact sanitized attachments, and the exact prompt once there is a question.
pub fn ask(ask: &Ask, code: Option<&Code>) -> Result<Value, Failure> {
    let mut attached = Vec::new();
    if let Some(sent) = &ask.sent {
        attached.push(("request", sanitize::sent(sent)));
    } else if let Some(request) = &ask.request {
        attached.push(("request", sanitize::request(request)));
    }
    if let Some(response) = &ask.response {
        attached.push(("response", sanitize::response(response)));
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
    let clean = |text: &str| secret_in(text.as_bytes()).is_none();
    let clean_attachments = attached.iter().all(|(_, text)| clean(text));
    let mut unchanged = Vec::new();
    attached.retain(|(kind, text)| {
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
    let finding = finding::of(ask.response.as_ref(), ask.error.is_some());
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
