//! The bots in the version of the Company library this Mac uses, read from git and not from the version's folder,
//! which a session on this Mac could write to.

use serde_json::{Value, json};

use crate::bots::bot_file;
use crate::cli::output::Failure;
use crate::library::bots::content;
use crate::library::place::State;
use crate::library::repo::{Entry, Repo};

pub struct Shelved {
    pub name: String,
    pub blob: String,
    /// The very text, by which a person says what they read.
    pub text: String,
    /// The bot, or why this Mesa cannot use it.
    pub file: Result<Value, String>,
    pub suggested: bool,
}

/// The library's path of the bot `name`.
pub fn path(name: &str) -> String {
    format!("bots/{name}.json")
}

/// The name of the bot whose file `path` is.
pub fn name(path: &str) -> Option<&str> {
    let name = path.strip_prefix("bots/")?.strip_suffix(".json")?;
    crate::library::content::slug(name).then_some(name)
}

/// The bots of `library.yaml`'s `suggested`; anything else there suggests none.
fn suggested(yaml: &str) -> Vec<String> {
    let read = crate::shared::yaml::parse(yaml).unwrap_or_default();
    let names = read["suggested"].as_array().into_iter().flatten();
    names.filter_map(Value::as_str).map(str::to_owned).collect()
}

/// Every bot, the suggested ones first.
pub fn read(repo: &Repo, state: &State) -> Result<Vec<Shelved>, Failure> {
    let unread = |why: String| Failure::internal(format!("the library's bots do not read: {why}"));
    let tree = state
        .ledger
        .files(repo, &state.version.commit)
        .map_err(unread)?;
    of(repo, tree).map_err(unread)
}

/// The bots in `tree`.
pub fn of(repo: &Repo, mut tree: Vec<Entry>) -> Result<Vec<Shelved>, String> {
    tree.retain(|e| e.path == "library.yaml" || name(&e.path).is_some());
    let files = repo
        .files(&tree)
        .ok_or("git has other files under their names")?;
    let texts = files
        .iter()
        .map(|f| String::from_utf8_lossy(&f.bytes).into_owned());
    let all: Vec<(&Entry, String)> = tree.iter().zip(texts).collect();
    let yaml = all.iter().find(|(e, _)| e.path == "library.yaml");
    let first = suggested(yaml.map_or("", |(_, text)| text));
    let mut bots: Vec<Shelved> = all
        .iter()
        .filter_map(|(entry, text)| {
            let name = name(&entry.path)?;
            // One that came with a version from before this Mesa read bots was never checked.
            let file = match content::refusal(name, text) {
                Some(why) => Err(format!("its file {why}")),
                None => bot_file::read(text).map_err(|refused| refused.message),
            };
            Some(Shelved {
                name: name.into(),
                blob: entry.blob.clone(),
                text: text.clone(),
                file,
                suggested: first.iter().any(|s| s == name),
            })
        })
        .collect();
    let place = |bot: &Shelved| {
        first
            .iter()
            .position(|s| *s == bot.name)
            .unwrap_or(usize::MAX)
    };
    bots.sort_by_key(|bot| (place(bot), bot.name.clone()));
    Ok(bots)
}

impl Shelved {
    /// As a list shows it.
    pub fn row(&self) -> Value {
        let mut row = json!({"name": self.name, "suggested": self.suggested});
        match &self.file {
            Err(why) => row["problem"] = json!(why),
            Ok(file) => {
                row["purpose"] = json!(file["purpose"].as_str().unwrap_or_default().trim());
                row["wakes"] = json!(crate::library::bots::words::wakes(file));
                row["skills"] = json!(file["skills"].as_array().cloned().unwrap_or_default());
                for key in crate::library::bots::parts::RUNS_ON {
                    row[*key] = file[*key].clone();
                }
            }
        }
        row
    }
}
