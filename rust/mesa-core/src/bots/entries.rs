//! What the profile keeps of each bot beside its record: a file of its own with one entry a bot, by the
//! bot's id (bots/memory/log.rs, bots/look_around/store.rs).

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::S;
use crate::shared::formats::yaml_list;

pub(crate) struct Entries {
    /// The file's name in the profile's folder, and the comment it starts with.
    pub file: &'static str,
    pub header: &'static str,
    pub schema: fn() -> S,
    /// The entry of a bot that nothing is kept of yet.
    pub blank: fn(&Value) -> Value,
}

impl Entries {
    pub fn path(&self, call: &Call) -> PathBuf {
        Path::new(&crate::profile::context::path_of(call, "root")).join(self.file)
    }

    pub fn all(&self, call: &Call) -> Result<Vec<Value>, Failure> {
        yaml_list::read(&self.path(call), &(self.schema)())
    }

    /// What is kept of `bot`, blank when that is nothing yet.
    pub fn of(&self, call: &Call, bot: &Value) -> Result<Value, Failure> {
        let mut all = self.all(call)?.into_iter();
        let found = all.find(|entry| entry["bot"] == bot["id"]);
        Ok(found.unwrap_or_else(|| (self.blank)(bot)))
    }

    pub fn update<T>(
        &self,
        call: &Call,
        bot: &Value,
        change: impl FnOnce(&mut Value) -> T,
    ) -> Result<T, Failure> {
        yaml_list::update(&self.path(call), &(self.schema)(), self.header, |all| {
            let at = all.iter().position(|entry| entry["bot"] == bot["id"]);
            let at = at.unwrap_or_else(|| {
                all.push((self.blank)(bot));
                all.len() - 1
            });
            Ok(change(&mut all[at]))
        })
    }

    /// Everything kept of a bot that is removed, taken out.
    pub fn forget(&self, call: &Call, bot: &Value) -> Result<(), Failure> {
        let file = self.path(call);
        if !file.exists() {
            return Ok(());
        }
        yaml_list::update(&file, &(self.schema)(), self.header, |all| {
            all.retain(|entry| entry["bot"] != bot["id"]);
            Ok(())
        })
    }
}
