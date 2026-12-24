//! What Mesa remembers of a host on this machine, as `mesa.*` in its own git file, which git skips:
//!   mesa.login            a login Mesa made: the account's name, or `true` where the program has one alone
//!   mesa.alias            a name of the Mac's SSH config that leads to the host
//!   mesa.several          there is more than one account here
//!   mesa.<repo>.account   the account that repository uses
//!   mesa.before           gh's active account while another is signed in to (another.rs)
//!   mesa.email, mesa.me   whose Bitbucket token it is (token.rs)
//!   mesa.twg              twg was given that token as its own

use super::hosts::Host;
use super::settings;

#[derive(Default)]
pub struct Notes(Vec<(String, String)>);

impl Notes {
    pub fn of(host: &Host) -> Notes {
        let file = settings::file(host);
        // Asked by each call to gh and twg, also on a Mac, which has none.
        if !file.exists() {
            return Notes::default();
        }
        let file = file.to_string_lossy();
        let args = ["--file", &file, "--null", "--get-regexp", r"^mesa\."];
        let all = settings::git(&args).unwrap_or_default();
        let all = all.split('\0').filter_map(|one| one.split_once('\n'));
        Notes(all.map(|(k, v)| (k.to_owned(), v.to_owned())).collect())
    }

    pub fn all(&self) -> &[(String, String)] {
        &self.0
    }

    pub fn each<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> {
        let its = self.0.iter().filter(move |(name, _)| name == key);
        its.map(|(_, value)| value.as_str())
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| &**v)
    }

    /// `value` alone, or none.
    pub fn set(&mut self, key: &str, value: Option<&str>) {
        self.0.retain(|(name, _)| name != key);
        if let Some(value) = value {
            self.0.push((key.to_owned(), value.to_owned()));
        }
    }

    pub fn add(&mut self, key: &str, value: &str) {
        if !self.each(key).any(|one| one == value) {
            self.0.push((key.to_owned(), value.to_owned()));
        }
    }

    /// How many accounts there are.
    pub fn count(&mut self, accounts: usize) {
        self.set("mesa.several", (accounts > 1).then_some("true"));
    }

    pub fn several(&self) -> bool {
        self.get("mesa.several").is_some()
    }

    /// Each repository with an account kept, `owner/name`, and that account.
    pub fn repositories(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().filter_map(|(key, value)| {
            let repo = key.strip_prefix("mesa.")?.strip_suffix(".account")?;
            Some((repo, value.as_str()))
        })
    }

    /// The account `repo` uses. A host reads a repository's name in any case.
    pub fn account(&self, repo: &str) -> Option<&str> {
        let mut all = self.repositories();
        all.find(|(one, _)| one.eq_ignore_ascii_case(repo))
            .map(|(_, account)| account)
    }

    pub fn keep(&mut self, repo: &str, account: &str) {
        let key = format!("mesa.{repo}.account");
        self.0.retain(|(name, _)| !name.eq_ignore_ascii_case(&key));
        self.0.push((key, account.to_owned()));
    }

    /// Forgets a login: that Mesa made it, and the repositories that use it.
    pub fn drop_account(&mut self, account: &str) {
        self.0.retain(|(key, value)| {
            value != account || !(key == "mesa.login" || key.ends_with(".account"))
        });
    }
}

/// `all` as a git config file has it.
pub fn entries(all: &[(String, String)]) -> String {
    let plain = |text: &str| text.replace('\\', "\\\\").replace('"', "\\\"");
    let one = |(key, value): &(String, String)| {
        let (section, rest) = key.split_once('.')?;
        let (section, name) = match rest.rsplit_once('.') {
            Some((of, name)) => (format!("{section} \"{}\"", plain(of)), name),
            None => (section.to_owned(), rest),
        };
        Some(format!("[{section}]\n\t{name} = \"{}\"\n", plain(value)))
    };
    all.iter().filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_has_one_account_in_any_case_and_a_login_leaves_whole() {
        let mut notes = Notes::default();
        notes.add("mesa.login", "kelp");
        notes.keep("Tide/cove.app", "pebble");
        notes.keep("tide/Cove.app", "kelp");
        notes.keep("tide/reef", "pebble");
        assert_eq!(notes.account("TIDE/cove.app"), Some("kelp"));
        assert_eq!(notes.repositories().count(), 2);
        notes.drop_account("kelp");
        assert_eq!(notes.get("mesa.login"), None);
        assert_eq!(
            notes.repositories().collect::<Vec<_>>(),
            [("tide/reef", "pebble")]
        );
        assert_eq!(
            entries(notes.all()),
            "[mesa \"tide/reef\"]\n\taccount = \"pebble\"\n"
        );
        let odd = [("a.x\"y.b".to_owned(), "!'/a\\b'".to_owned())];
        assert_eq!(entries(&odd), "[a \"x\\\"y\"]\n\tb = \"!'/a\\\\b'\"\n");
    }
}
