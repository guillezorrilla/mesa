//! The answers so far, one file for each team in the profile's `company` folder. It is kept as the keys of
//! a Managed config, and holds no secret.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::parts::Part;
use super::secrets;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::context::{current, path_of};
use crate::profile::managed::{self, Managed, put};
use crate::shared::state::new_uuid;

/// The setup of everyone who is in no team.
pub(super) const EVERYONE: &str = "everyone";
/// Stands for a secret where nobody needs it: 32 bytes of nothing, and a word.
const NO_KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
const NO_SECRET: &str = "kept in the Keychain";

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Draft {
    #[serde(skip)]
    pub team: String,
    /// Device management knows the file by it.
    pub id: String,
    pub name: String,
    pub parts: Vec<Part>,
    /// By dotted key, those of a part that is not picked too, so picking it again brings them back.
    pub settings: Map<String, Value>,
    pub product: Option<String>,
    /// The company's shares have a key.
    pub key_made: bool,
    /// All the answers as they were when the file was made.
    pub made: Value,
    /// By part, the answers its last good check was of.
    pub passed: Map<String, Value>,
    /// The parts whose answer is "not now".
    pub later: Vec<Part>,
    /// All the answers as they were when someone looked them over.
    pub checked: Value,
    /// The same when they were sent, by whom they went to.
    pub sent: Map<String, Value>,
}

/// Whether the secrets are in the settings, or only that they are there.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Secrets {
    Told,
    Real,
}

fn folder(call: &Call) -> PathBuf {
    Path::new(&path_of(call, "root")).join("company")
}

/// The team `call` is about.
fn team(call: &Call) -> Result<String, Failure> {
    let team = call.values.value("team").unwrap_or(EVERYONE);
    valid(team).map(|()| team.to_owned())
}

pub(super) fn valid(team: &str) -> Result<(), Failure> {
    match crate::profile::profiles::valid(team) {
        true => Ok(()),
        false => Err(
            Failure::usage("A team's name is small letters, digits and dashes.")
                .with(json!({"field": "team"})),
        ),
    }
}

/// The teams that have a setup of their own.
pub(super) fn teams(call: &Call) -> Vec<String> {
    let files = std::fs::read_dir(folder(call)).into_iter().flatten();
    let names = files.flatten().filter_map(|file| {
        let name = file.file_name().into_string().ok()?;
        Some(name.strip_suffix(".json")?.to_owned())
    });
    let mut names: Vec<String> = names
        .filter(|name| name != EVERYONE && valid(name).is_ok())
        .collect();
    names.sort();
    names
}

impl Draft {
    fn file(call: &Call, team: &str) -> PathBuf {
        folder(call).join(format!("{team}.json"))
    }

    /// The draft `call` is about; none when nobody began one.
    pub fn read(call: &Call) -> Result<Option<Draft>, Failure> {
        Draft::of_team(call, team(call)?)
    }

    fn of_team(call: &Call, team: String) -> Result<Option<Draft>, Failure> {
        let file = Draft::file(call, &team);
        if !file.exists() {
            return match team == EVERYONE {
                true => Ok(None),
                false => Err(Failure::new(
                    "not_found",
                    format!("no team {team}: mesa company team {team} makes one"),
                )),
            };
        }
        let text = crate::shared::state::read_text(&file)?;
        let draft: Draft = serde_json::from_str(&text)
            .map_err(|_| Failure::internal(format!("{} does not read", file.display())))?;
        Ok(Some(Draft { team, ..draft }))
    }

    pub fn required(call: &Call) -> Result<Draft, Failure> {
        let none = || {
            Failure::usage("Pick what to set up first: mesa company parts")
                .with(json!({"reason": "no_setup"}))
        };
        Draft::read(call)?.ok_or_else(none)
    }

    pub fn begun(call: &Call) -> Result<Draft, Failure> {
        if let Some(draft) = Draft::read(call)? {
            return Ok(draft);
        }
        Ok(Draft {
            team: EVERYONE.into(),
            id: new_uuid()?,
            ..Draft::default()
        })
    }

    pub fn save(&self, call: &Call) -> Result<(), Failure> {
        let folder = folder(call);
        std::fs::create_dir_all(&folder).map_err(|e| Failure::internal(e.to_string()))?;
        let text = serde_json::to_vec_pretty(self).unwrap_or_default();
        crate::shared::state::written(&Draft::file(call, &self.team), &text, 0o600)
    }

    /// This setup again for `team`, with the same secrets, so its shares open for the others too. Nobody
    /// has looked that one over or sent it.
    pub fn copied(&self, call: &Call, team: &str) -> Result<Draft, Failure> {
        valid(team)?;
        if Draft::file(call, team).exists() {
            return Err(Failure::usage(format!("There is a team {team} already."))
                .with(json!({"field": "team"})));
        }
        Ok(Draft {
            team: team.into(),
            id: new_uuid()?,
            made: Value::Null,
            checked: Value::Null,
            sent: Map::new(),
            ..self.clone()
        })
    }

    pub fn remove(call: &Call, team: &str) -> Result<(), Failure> {
        std::fs::remove_file(Draft::file(call, team)).map_err(|e| Failure::internal(e.to_string()))
    }

    pub fn has(&self, part: Part) -> bool {
        self.parts.contains(&part)
    }

    /// The answers of `part`.
    pub fn of(&self, part: Part) -> Map<String, Value> {
        let ours = self.settings.iter();
        let ours = ours.filter(|(key, _)| part.keys().contains(&key.as_str()));
        ours.map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    /// Puts `answers` in the place of the ones `part` had.
    pub fn answer(&mut self, part: Part, answers: Map<String, Value>) {
        self.settings
            .retain(|key, _| !part.keys().contains(&key.as_str()));
        self.settings.extend(answers);
    }

    /// Whether the last check of `part` was of these answers and went well.
    pub fn has_passed(&self, part: Part) -> bool {
        self.passed.get(part.id()) == Some(&json!(self.of(part)))
    }

    pub fn pass(&mut self, part: Part) {
        self.passed.insert(part.id().into(), json!(self.of(part)));
    }

    /// Whether device management has to fill in who uses the Mac: a record is collected and nobody signs
    /// in.
    pub fn needs_person(&self) -> bool {
        self.has(Part::Record) && !self.has(Part::SignIn)
    }

    /// What the file for `parts` holds, as a tree by key.
    pub fn tree(
        &self,
        call: &Call,
        parts: &[Part],
        with: Secrets,
    ) -> Result<Map<String, Value>, Failure> {
        let mut tree = json!({"org": {"id": org_id(&self.name), "name": self.name}});
        if self.needs_person()
            && parts.contains(&Part::Record)
            && let Some(variable) = super::products::person(self.product.as_deref())
        {
            put(&mut tree, "org.person", json!(variable));
        }
        for part in parts {
            for (key, value) in self.of(*part) {
                put(&mut tree, &key, value);
            }
        }
        // The skills go where the work is: people work in the profile the record names, when there is one.
        if tree["library"].is_object() && tree["library"]["profiles"].is_null() {
            let work = self.settings.get("audit.profiles");
            let work = work.filter(|_| self.has(Part::Record)).cloned();
            let profiles = work.unwrap_or_else(|| json!(["default"]));
            put(&mut tree, "library.profiles", profiles);
        }
        let profile = current(call);
        if tree["sharing"]["audience"] == "company" {
            let key = match with {
                Secrets::Real => secrets::share_key(&profile, self.key_made || any_key_made(call))?,
                Secrets::Told => NO_KEY.into(),
            };
            put(&mut tree, "sharing.companyKeys", json!([key]));
        }
        if tree["signIn"]["provider"] == "google" && tree["signIn"]["clientId"].is_string() {
            let secret = match with {
                Secrets::Real => secrets::google(&profile)?,
                Secrets::Told => NO_SECRET.into(),
            };
            put(&mut tree, "signIn.clientSecret", json!(secret));
        }
        match tree {
            Value::Object(tree) => Ok(tree),
            _ => unreachable!("put keeps the top a map"),
        }
    }

    /// `tree` checked by the reader of a Managed config. It is only looked at: every rule is asked of
    /// `managed::current`, which no draft reaches.
    pub fn looked_at(
        &self,
        call: &Call,
        parts: &[Part],
        with: Secrets,
    ) -> Result<Managed, Failure> {
        managed::sorted(self.tree(call, parts, with)?).map_err(|why| {
            let field = why.split([':', ' ']).next().unwrap_or_default();
            let part = Part::ALL.iter().find(|part| part.keys().contains(&field));
            Failure::usage(format!("This does not work: {why}."))
                .with(json!({"field": field, "part": part.map(|p| p.id())}))
        })
    }
}

/// Whether a file with the company's key was made for anyone: every team has the same one.
fn any_key_made(call: &Call) -> bool {
    let all = teams(call).into_iter().chain([EVERYONE.to_owned()]);
    all.filter_map(|team| Draft::of_team(call, team).ok().flatten())
        .any(|draft| draft.key_made)
}

/// The company's name as an id in its records.
fn org_id(name: &str) -> String {
    let slug = crate::shared::text::slug::word_slug(name, 60).unwrap_or_default();
    match slug.is_empty() {
        true => "company".into(),
        false => slug,
    }
}
