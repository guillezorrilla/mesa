//! A pull request as an advisor has to know it: whether its checks let it be reviewed, which session
//! wrote it, and who may review it.

use serde_json::{Value, json};

use crate::agents::command::label;
use crate::bots::advisor::forced;
use crate::bots::crew::Crew;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::reach::Reached;

pub(crate) struct Pull {
    at: Reached,
    pub number: f64,
    pub detail: Value,
}

/// `project` reached through its origin.
pub(crate) fn reached(call: &Call, project: &str) -> Result<Reached, Failure> {
    crate::prs::reach::reach(call, project)
        .unwrap_or_else(|| Err(Failure::internal(format!("{project} does not read"))))
}

impl Pull {
    pub fn read(call: &Call, project: &str, number: f64) -> Result<Pull, Failure> {
        let at = reached(call, project)?;
        let detail = crate::prs::show::read(call, &at, number)?;
        Ok(Pull { at, number, detail })
    }

    pub fn project(&self) -> &str {
        &self.at.project
    }

    fn text(&self, key: &str) -> &str {
        self.detail[key].as_str().unwrap_or_default()
    }

    /// Its number, title and link, as a sentence names it.
    pub fn named(&self) -> String {
        let number = crate::shared::js_json::number_text(self.number);
        format!("PR #{number} ({})", self.text("url"))
    }

    /// The commit it is at, when the forge says.
    pub fn head(&self) -> Option<&str> {
        self.detail["headSha"].as_str()
    }

    /// Why it cannot be reviewed yet; none when it can.
    pub fn not_ready(&self) -> Option<String> {
        let state = self.text("state");
        if state != "open" {
            return Some(format!("it is {state}"));
        }
        let named = |state: &str| {
            let checks = self.detail["checkList"].as_array().into_iter().flatten();
            let checks = checks.filter(|c| c["state"] == state);
            let names: Vec<&str> = checks.filter_map(|c| c["name"].as_str()).collect();
            names.join(", ")
        };
        match self.detail["checks"].as_str() {
            Some("passing") => None,
            Some("failing") => Some(format!("its checks fail: {}", named("failing"))),
            Some(_) => Some(format!(
                "its checks have not finished: {}",
                named("pending")
            )),
            None if crate::automations::forges::checkless(self.text("updatedAt")) => None,
            None => Some("none of its checks has started yet".to_owned()),
        }
    }

    /// Why it needs the person whatever the review says.
    pub fn forced(&self, limit: u64) -> Result<Vec<String>, Failure> {
        let project = crate::projects::registry::project_full(&self.at.path)?;
        let human = project["advisor"]["human"].as_array().into_iter().flatten();
        let human: Vec<&str> = human.filter_map(Value::as_str).collect();
        Ok(forced::reasons(
            &self.detail,
            &self.moved_from()?,
            &human,
            limit,
        ))
    }

    /// Where each file it renames was: `detail` names only where it is now.
    fn moved_from(&self) -> Result<Vec<String>, Failure> {
        // shortcut: GitHub only; read the diffstat's old paths when an advisor works on Bitbucket.
        if self.at.provider != "github" {
            return Ok(Vec::new());
        }
        let number = crate::shared::js_json::number_text(self.number);
        let files = format!("repos/{}/pulls/{number}/files?per_page=100", self.at.repo);
        let args = ["api", &files, "--jq", ".[].previous_filename // empty"];
        let ran = crate::shared::process::run("gh", &args, 30);
        let ran = ran.ok_or_else(|| Failure::internal("gh did not answer in time"))?;
        if !ran.ok {
            let why = ran.detail().unwrap_or("it failed").to_owned();
            return Err(Failure::internal(format!(
                "gh could not list the files: {why}"
            )));
        }
        Ok(ran.stdout.lines().map(str::to_owned).collect())
    }

    /// The session that wrote it; none for one no session of this profile works on.
    pub fn author(&self, config: &Value, crew: &Crew) -> Option<Value> {
        let record = crew.on_branch(self.project(), self.text("branch"))?;
        Some(runner(config, crew, record))
    }

    /// What a record of it starts with, for the advisor `advisor` and its `author`.
    pub fn review(&self, advisor: &Value, author: &Value, state: &str) -> Value {
        let mut review = json!({
            "kind": crate::bots::advisor::store::PULL, "advisor": advisor["id"], "project": self.project(), "pr": self.detail["number"],
            "url": self.detail["url"], "title": self.detail["title"], "state": state,
            "author": author,
        });
        if let Some(head) = self.detail.get("headSha") {
            review["head"] = head.clone();
        }
        review
    }

    /// Whether `review` is a verdict on the commit it is at now.
    pub fn judged(&self, review: &Value) -> bool {
        review["state"] != "waiting"
            && review.get("head").is_some()
            && review.get("head") == self.detail.get("headSha")
    }

    /// `text` posted as a comment on it; the comment's link, when the forge gives one.
    pub fn comment(&self, text: &str) -> Result<Option<String>, Failure> {
        let number = crate::shared::js_json::number_text(self.number);
        if self.at.provider != "github" {
            let input = crate::prs::drafts::DraftInput {
                text,
                path: None,
                line: None,
                reply_to: None,
            };
            let made =
                crate::prs::drafts::create_comment(&self.at.repo, self.number, &input, false);
            return crate::prs::reach::unwrap(self.at.cli(), made).map(|_| None);
        }
        let args = [
            "pr",
            "comment",
            &number,
            "-R",
            &self.at.repo,
            "--body",
            text,
        ];
        let ran = crate::shared::process::run("gh", &args, 30);
        let ran = ran.ok_or_else(|| Failure::internal("gh did not answer in time"))?;
        if !ran.ok {
            let why = ran.detail().unwrap_or("it failed").to_owned();
            return Err(Failure::internal(format!("gh could not comment: {why}")));
        }
        let link = ran.stdout.trim();
        Ok(crate::prs::list::https_url(link).then(|| link.to_owned()))
    }
}

/// The pull request of `at` that `text` links to.
pub(crate) fn linked(at: &Reached, text: &str) -> Option<f64> {
    let base = match at.provider {
        "github" => format!("https://github.com/{}/pull/", at.repo),
        _ => format!("https://bitbucket.org/{}/pull-requests/", at.repo),
    };
    let from = text.to_ascii_lowercase().find(&base.to_ascii_lowercase())? + base.len();
    let digits: String = text
        .get(from..)?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// The open pull request of `at` on `branch`; none also when the forge does not answer.
pub(crate) fn open_on(at: &Reached, branch: &str) -> Option<f64> {
    let read = match at.provider {
        "github" => crate::prs::list::read(&at.repo),
        _ => crate::prs::bitbucket::read(&at.repo),
    };
    let (_, prs) = read?.ok()?;
    prs.iter().find(|pr| pr.branch == branch)?.number.as_f64()
}

/// The session `record` as what wrote or reviewed something: its bot, its agent and the model it runs on.
pub(crate) fn runner(config: &Value, crew: &Crew, record: &Value) -> Value {
    let agent = record["agent"].as_str().unwrap_or_default();
    let model = record["context"]["model"].as_str();
    let model = model.or(record["model"].as_str());
    let model = model.or(config["agents"][agent]["model"].as_str());
    let mut runner = json!({"session": record["id"], "agent": agent});
    if let Some(bot) = record["id"].as_str().and_then(|id| crew.bot_of(id)) {
        runner["bot"] = json!(bot);
    }
    if let Some(model) = model {
        runner["model"] = json!(model);
    }
    runner
}

/// Whether `a` and `b` run on one model: an alias, such as opus, is the model that has it in its name.
pub(crate) fn same_model(a: &Value, b: &Value) -> bool {
    if a["agent"] != b["agent"] {
        return false;
    }
    match (a["model"].as_str(), b["model"].as_str()) {
        (Some(a), Some(b)) => a.contains(b) || b.contains(a),
        (None, None) => true,
        // shortcut: a session on its agent's default model says which only after its first turn.
        _ => false,
    }
}

/// `runner` in words: its agent, and its model when it is known.
pub(crate) fn runs_on(runner: &Value) -> String {
    let agent = label(runner["agent"].as_str().unwrap_or_default());
    match runner["model"].as_str() {
        Some(model) => format!("{agent} ({model})"),
        None => agent.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alias_is_its_model_and_another_agent_is_never_the_same() {
        let on = |agent: &str, model: Option<&str>| json!({"agent": agent, "model": model});
        assert!(same_model(
            &on("claude", Some("opus")),
            &on("claude", Some("claude-opus-5-5"))
        ));
        assert!(same_model(&on("claude", None), &on("claude", None)));
        assert!(!same_model(
            &on("claude", Some("opus")),
            &on("claude", Some("sonnet"))
        ));
        assert!(!same_model(&on("codex", None), &on("claude", None)));
    }

    #[test]
    fn a_text_names_a_pull_request_only_by_its_link_on_the_project() {
        let at = Reached {
            project: "lantern-cove".into(),
            path: String::new(),
            agent: None,
            provider: "github",
            repo: "acme/lantern-cove".into(),
        };
        let pr = |text: &str| linked(&at, text);
        assert_eq!(
            pr("Opened https://github.com/Acme/lantern-cove/pull/12, green."),
            Some(12.0)
        );
        assert_eq!(pr("See https://github.com/acme/other/pull/12"), None);
        assert_eq!(pr("Opened #12"), None);
    }
}
