//! What goes between the copy of a Company library's repository (repo.rs) and its host: the main
//! branch and the marks brought here, and a commit or a mark sent.

use crate::library::host::Account;
use crate::library::repo::{APPROVED, MAIN, MARKS, ROLES, Repo, SETTINGS, number};
use crate::shared::process::Ran;

/// gh's sign-in, for a person whose git has none of its own for GitHub.
const GH: [&str; 2] = [
    "-c",
    "credential.https://github.com.helper=!gh auth git-credential",
];

/// Git's own words for a run that failed.
fn said(ran: &Ran) -> Result<(), String> {
    if ran.ok {
        return Ok(());
    }
    let said = crate::shared::untrusted::clean(ran.detail().unwrap_or_default());
    Err(said.chars().take(300).collect())
}

impl Repo {
    fn reach(&self, args: &[&str]) -> Option<Ran> {
        let dir = format!("--git-dir={}", self.dir.display());
        let all = [&[dir.as_str()], &SETTINGS[..], &GH[..], args].concat();
        let quiet = [("GIT_TERMINAL_PROMPT", "0")];
        crate::shared::process::run_input_env("git", &all, 120, b"", &quiet)
    }

    /// The main branch and the marks as `url` has them; git's own words when it cannot be reached.
    /// A mark that was moved at the host is refused by git, and the one here stays.
    pub fn fetch(&self, url: &str) -> Result<(), String> {
        let run = |spec: &str| {
            let flags = ["fetch", "-q", "--no-tags", "--no-write-fetch-head"];
            self.reach(&[&flags[..], &[url, spec]].concat())
        };
        let ran = run(&format!("+refs/heads/main:{MAIN}")).ok_or("git took too long")?;
        said(&ran)?;
        // Roles last, so they are never older than the versions they answer for.
        for kind in [APPROVED, ROLES] {
            self.tidy(kind);
            let ran = run(&format!("refs/tags/{kind}*:{MARKS}{kind}*"));
            if !ran.is_some_and(|ran| ran.ok) && !self.has_all(url, kind) {
                return Err(format!("not all of its marks {kind}* could be read"));
            }
        }
        Ok(())
    }

    /// Without what is no mark, as `approved-7/x`, which would keep `approved-7` from arriving.
    fn tidy(&self, kind: &str) {
        let refs = self.text(&["for-each-ref", "--format=%(refname)", MARKS]);
        let refs = refs.unwrap_or_default();
        let odd = refs.lines().filter(|name| {
            let name = name.strip_prefix(MARKS).unwrap_or_default();
            name.starts_with(kind) && number(name, kind).is_none()
        });
        for name in odd {
            let _ = self.text(&["update-ref", "-d", name]);
        }
    }

    /// Whether each mark of a kind at `url` is here by its name, so git refused only moved ones.
    fn has_all(&self, url: &str, kind: &str) -> bool {
        let pattern = format!("refs/tags/{kind}*");
        let list = [&GH[..], &["ls-remote", "--refs", url, &pattern]].concat();
        let Some(there) = self.text(&list) else {
            return false;
        };
        let names = there.lines().filter_map(|l| l.split_once("\trefs/tags/"));
        let mut names = names.filter(|(_, name)| number(name, kind).is_some());
        names.all(|(_, name)| {
            let here = format!("{MARKS}{name}");
            self.text(&["show-ref", "--verify", "--quiet", &here])
                .is_some()
        })
    }

    /// `object` sent to `url` as `name`, which is new there: git refuses to replace a mark, and a
    /// branch that went on.
    pub fn send(&self, url: &str, object: &str, name: &str) -> Result<(), String> {
        let spec = format!("{object}:{name}");
        let ran = self.reach(&["push", "-q", "--no-verify", url, &spec]);
        said(&ran.ok_or("git took too long")?)
    }

    /// A first commit of `files`, by `account`.
    pub fn first(&self, files: &[(&str, String)], account: &Account) -> Option<String> {
        let one = |bytes: Vec<u8>| Some(String::from_utf8(bytes).ok()?.trim().to_owned());
        let mut tree = String::new();
        for (path, text) in files {
            let blob = one(self.bytes(&["hash-object", "-w", "--stdin"], Some(text))?)?;
            tree += &format!("100644 blob {blob}\t{path}\n");
        }
        let tree = one(self.bytes(&["mktree"], Some(&tree))?)?;
        let name = format!("user.name={}", account.login);
        let email = format!("user.email={}", account.address());
        let who = ["-c", &name, "-c", &email, "-c", "commit.gpgSign=false"];
        let commit = [
            "commit-tree",
            "--no-gpg-sign",
            &tree,
            "-m",
            "Start the library",
        ];
        one(self.bytes(&[&who[..], &commit[..]].concat(), None)?)
    }

    /// The object of a tag that says `text`, kept here until it is sent.
    pub fn keep_tag(&self, text: &str) -> Option<String> {
        let kept = self.bytes(&["hash-object", "-t", "tag", "-w", "--stdin"], Some(text))?;
        Some(String::from_utf8(kept).ok()?.trim().to_owned())
    }
}
