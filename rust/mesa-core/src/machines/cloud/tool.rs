//! A cloud's own program, run with a folder of Mesa's own: the person's other sign-ins and settings are neither
//! read nor changed, and it never waits for an answer.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::refused::{Page, Refused};
use crate::shared::process::{Ran, program, run_line};
use crate::vault::kept_git::private_folder;

/// How long a call may take: turning on a service and making a machine take minutes.
pub const SECONDS: u64 = 300;

pub struct Tool {
    pub program: &'static str,
    pub short: &'static str,
    /// Where to get it.
    pub get: Page,
    /// The folder of its sign-in in `~/.mesa`.
    pub folder: &'static str,
    /// Whether a variable of the person's would change what it does.
    pub theirs: fn(&str) -> bool,
    /// Its settings, where `@` is the folder: it asks nothing and tells nobody.
    pub settings: &'static [&'static str],
}

impl Tool {
    /// Where the sign-in is, for this user alone.
    pub fn folder(&self) -> PathBuf {
        Path::new(&crate::profile::context::home())
            .join(".mesa")
            .join(self.folder)
    }

    /// The command line of it with `args`.
    pub fn line(&self, args: &[&str]) -> Vec<String> {
        let mut words = vec![program("/usr/bin/env")];
        let names = std::env::vars_os().filter_map(|(name, _)| name.into_string().ok());
        for name in names.filter(|name| (self.theirs)(name)) {
            words.extend(["-u".to_owned(), name]);
        }
        let folder = self.folder().display().to_string();
        words.extend(self.settings.iter().map(|set| set.replace('@', &folder)));
        words.push(self.program.to_owned());
        words.extend(args.iter().map(|word| (*word).to_owned()));
        words
    }

    pub fn ran(&self, args: &[&str]) -> Result<Ran, Refused> {
        // A managed config that cannot be used stops what leaves this Mac.
        crate::profile::managed::current()?;
        private_folder(&self.folder())?;
        if !crate::shared::programs::which::on_path(self.program) {
            return Err(Refused::no_tool(self.short, self.program, self.get));
        }
        run_line(&self.line(args), SECONDS, b"").ok_or_else(|| Refused::slow(self.short))
    }

    /// What it said, none when it said nothing.
    pub fn read(&self, ran: &Ran) -> Result<Value, Refused> {
        match ran.stdout.trim() {
            "" => Ok(Value::Null),
            said => serde_json::from_str(said).map_err(|_| Refused::unread(self.short)),
        }
    }
}
