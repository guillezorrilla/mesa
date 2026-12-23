//! What a repository the company has already would bring to a library: its Skills in `skills/` and in
//! `.claude/skills/`, each ready to share or with why it is not. It only reads, in a copy that is gone after.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::content::{self, File};
use crate::library::desk::failed;
use crate::library::host::Place as At;
use crate::library::place::{Place, remove};
use crate::library::repo::{Entry, Repo};
use crate::library::way::Way;

const HERE: &str = "skills/";
/// Where a team keeps the ones of its own setup, which a library copies and never touches.
const SETUP: &str = ".claude/skills/";

pub struct Skill {
    pub name: String,
    /// In the team's own setup.
    pub setup: bool,
    /// Its files, by their paths in a library.
    pub files: Vec<File>,
    /// Why no library may hold it.
    pub why: Option<String>,
}

pub struct Found {
    pub at: At,
    pub url: String,
    /// The branch it opens with, and its newest commit.
    pub branch: String,
    pub tip: String,
    pub private: bool,
    /// The company's name, where it is a library already.
    pub library: Option<String>,
    pub skills: Vec<Skill>,
    /// What stands in `skills/` and is no folder.
    loose: Vec<String>,
}

fn wrong(why: &str) -> Failure {
    Failure::usage(why).with(json!({"field": "repository"}))
}

/// `f` with the repository at `address` read.
pub fn read<R>(
    call: &Call,
    address: &str,
    f: impl FnOnce(&Repo, &Found) -> Result<R, Failure>,
) -> Result<R, Failure> {
    let address = address.trim();
    let address = match address.contains("://") || address.starts_with("git@") {
        true => address.to_owned(),
        false => format!("https://{address}"),
    };
    let at = crate::library::host::place(&address).map_err(|_| {
        wrong("Type the address of a repository at GitHub or Bitbucket, such as github.com/your-company/skills.")
    })?;
    let trial = Place::here(call).trial();
    let done = crate::library::take::copy(&trial).and_then(|repo| {
        let repo = Repo {
            way: Way::PullRequests,
            ..repo
        };
        f(&repo, &found(&repo, at)?)
    });
    let _ = remove(&trial.dir);
    done
}

fn found(repo: &Repo, at: At) -> Result<Found, Failure> {
    let url = format!("https://{}/{}", at.host.site(), at.repository());
    let unread = |why: String| {
        let host = at.host.name();
        wrong(&format!(
            "Mesa could not read {}. Are you signed in to {host}, and may you open it? {why}",
            at.repository()
        ))
    };
    let branch = repo.look_at(&url).map_err(unread)?;
    let private = at.is_private().map_err(failed)?;
    let tip = repo.main().ok_or_else(|| unread(String::new()))?;
    let all = repo.listed(&tip).map_err(Failure::internal)?;
    let shipped = crate::library::take::shipped()?;
    let mut skills = Vec::new();
    for (root, setup) in [(HERE, false), (SETUP, true)] {
        for name in folders(&all, root) {
            if skills.iter().any(|s: &Skill| s.name == name) {
                continue;
            }
            let (files, why) = match judged(repo, &all, root, &name, &shipped) {
                Ok(files) => (files, None),
                Err(why) => (Vec::new(), Some(crate::shared::untrusted::clean(&why))),
            };
            skills.push(Skill {
                name,
                setup,
                files,
                why,
            });
        }
    }
    let loose = all.iter().filter_map(|e| e.path.strip_prefix(HERE));
    let loose = loose.filter(|rest| !rest.contains('/')).map(str::to_owned);
    let about = all.iter().find(|e| e.path == "library.yaml");
    let library = about.map(|e| {
        let text = repo.files(std::slice::from_ref(e));
        let text = text.and_then(|f| String::from_utf8(f.into_iter().next()?.bytes).ok());
        content::name(&text.unwrap_or_default())
    });
    let library = library.transpose().map_err(|why| {
        wrong(&format!(
            "This repository has a library.yaml that is not Mesa's: {why}."
        ))
    })?;
    Ok(Found {
        loose: loose.collect(),
        at,
        url,
        branch,
        tip,
        private,
        library,
        skills,
    })
}

/// The names of the folders right in `root`, each once.
fn folders(all: &[Entry], root: &str) -> Vec<String> {
    let names = all.iter().filter_map(|e| {
        let (name, _) = e.path.strip_prefix(root)?.split_once('/')?;
        Some(name.to_owned())
    });
    let mut names: Vec<String> = names.collect();
    names.sort();
    names.dedup();
    names
}

/// The files of the Skill `name` in `root` as a library would have them, or why none may.
fn judged(
    repo: &Repo,
    all: &[Entry],
    root: &str,
    name: &str,
    shipped: &[String],
) -> Result<Vec<File>, String> {
    if !content::slug(name) {
        return Err("Its name may have only small letters, digits and dashes".into());
    }
    let (from, to) = (format!("{root}{name}/"), format!("skills/{name}/"));
    let own = all.iter().filter(|e| e.path.starts_with(&from));
    let own: Vec<Entry> = own.cloned().collect();
    let short = |path: &str| path.replacen(&from, "", 1);
    if let Some(link) = own.iter().find(|e| !e.is_plain()) {
        return Err(format!("{} is a link to somewhere else", short(&link.path)));
    }
    if let Some(large) = own.iter().find(|e| e.is_large()) {
        return Err(format!("{} is too large", short(&large.path)));
    }
    let mut files = repo.files(&own).ok_or("Its files do not read")?;
    for file in &mut files {
        file.path = file.path.replacen(&from, &to, 1);
    }
    let mut whole = files.clone();
    whole.push(library(
        content::about("A company", &[]).unwrap_or_default(),
    ));
    if let Some(why) = content::refusal(&whole, shipped) {
        return Err(why.replace(&to, ""));
    }
    let key = files.iter().find_map(|f| {
        let secret = crate::decisions::guardrail_patterns::secret;
        let what = secret(&String::from_utf8_lossy(&f.bytes)).or_else(|| secret(&f.path))?;
        Some(format!(
            "{} holds what looks like a key ({what})",
            f.path.replacen(&to, "", 1)
        ))
    });
    key.map_or(Ok(files), Err)
}

/// The `library.yaml` that says `text`.
pub fn library(text: String) -> File {
    File {
        path: "library.yaml".into(),
        executable: false,
        bytes: text.into_bytes(),
    }
}

impl Found {
    pub fn ready(&self) -> impl Iterator<Item = &Skill> {
        self.skills.iter().filter(|s| s.why.is_none())
    }

    /// What of `skills/` a library here has to leave out.
    pub fn leaves_out(&self) -> Vec<String> {
        let skills = self.skills.iter().filter(|s| !s.setup && s.why.is_some());
        let mut out: Vec<String> = skills.map(|s| s.name.clone()).collect();
        out.extend(self.loose.iter().cloned());
        out
    }

    /// The tree of all its files with the `library.yaml` that makes it `company`'s library, or why it cannot be one
    /// where it is.
    pub fn as_library(&self, repo: &Repo, company: &str) -> Result<String, String> {
        let host = self.at.host.name();
        if !self.private {
            return Err(format!(
                "Anyone can read this repository. To use it where it is, make it private at {host} first."
            ));
        }
        if self.branch != "main" {
            return Err(format!(
                "Mesa reads the branch main, and this repository opens with {}.",
                crate::shared::untrusted::clean(&self.branch)
            ));
        }
        if repo.had_people(&self.tip) != Some(false) {
            return Err(
                "It has, or had, a file called people, which only a library with signed approvals has."
                    .into(),
            );
        }
        if self.ready().next().is_none() {
            return Err("No skill in it is ready to share.".into());
        }
        if !self.ready().any(|s| !s.setup) {
            return Err("Mesa does not change your team's own setup in .claude/skills.".into());
        }
        let about = content::about(company, &self.leaves_out());
        let about = about.ok_or("the company's name does not fit")?;
        let unread = || "its files do not read".to_owned();
        let mut all = repo.listed(&self.tip)?;
        all.extend(repo.entries(&[library(about)]).ok_or_else(unread)?);
        let tree = repo.tree_of(&all).ok_or_else(unread)?;
        // As every Mac will read it.
        let files = repo
            .files(&repo.held(repo.tree(&tree)?))
            .ok_or_else(unread)?;
        match content::refusal(&files, &crate::library::take::shipped().unwrap_or_default()) {
            Some(why) => Err(format!("A library cannot hold what is there: {why}.")),
            None => Ok(tree),
        }
    }

    pub fn said(&self, repo: &Repo) -> (Value, String) {
        let ready: Vec<Value> = self
            .ready()
            .map(|s| json!({"name": s.name, "setup": s.setup}))
            .collect();
        let change = self.skills.iter().filter(|s| s.why.is_some());
        let change: Vec<Value> = change
            .map(|s| json!({"name": s.name, "setup": s.setup, "why": s.why}))
            .collect();
        let why_not = match self.library {
            Some(_) => None,
            None => self.as_library(repo, "A company").err(),
        };
        let names = ready.iter().filter_map(|s| s["name"].as_str());
        let mut lines = vec![
            format!(
                "{} holds {} skills. Nothing was changed there.",
                self.at.repository(),
                self.skills.len()
            ),
            format!("  ready to share: {}", names.collect::<Vec<_>>().join(", ")),
        ];
        lines.extend(self.skills.iter().filter_map(|s| {
            let why = s.why.as_ref()?;
            Some(format!("  {} needs a change first: {why}", s.name))
        }));
        lines.extend(
            self.library
                .iter()
                .map(|name| format!("It is {name}'s library already.")),
        );
        lines.extend(why_not.iter().map(|why| format!("Not where it is: {why}")));
        let data = json!({
            "repository": self.at.repository(), "url": self.url, "host": self.at.host.name(),
            "private": self.private, "library": self.library, "ready": ready, "change": change,
            "inPlace": why_not.is_none(), "whyNot": why_not,
        });
        (data, lines.join("\n"))
    }
}
