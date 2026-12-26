//! What goes between the copy of a Company library's repository (repo/mod.rs) and its host: the main
//! branch and the marks brought here, and a commit or a mark sent.

use crate::library::host::Host;
use crate::library::repo::{APPROVED, MAIN, MARKS, ROLES, Repo, SETTINGS, number};
use crate::library::way::Way;
use crate::shared::process::Ran;

/// gh's sign-in and no other: git gives what one helper answered to each of them to keep, so beside
/// macOS's own helper gh's token would end up in the person's keychain.
const GH: [&str; 4] = [
    "-c",
    "credential.https://github.com.helper=",
    "-c",
    "credential.https://github.com.helper=!gh auth git-credential",
];

/// Git's own words for a run that failed.
fn said(ran: &Ran) -> Result<(), String> {
    if ran.ok {
        return Ok(());
    }
    let said = ran.detail().unwrap_or_default();
    Err(crate::shared::text::untrusted::cut_at_word(said, 300))
}

/// Whether the host answered as if the repository were not there, which it also does to an account that
/// may not see it.
fn unseen(said: &str) -> bool {
    let said = said.to_lowercase();
    said.contains("repository not found") || said.contains("may not have access to this repository")
}

impl Repo {
    /// Git at the host with gh's sign-in, or where gh has none with the one the person's git has of its
    /// own, which at Bitbucket may be an SSH key. What the host refused to one account is not tried with
    /// another.
    fn reach(&self, args: &[&str]) -> Option<Ran> {
        let dir = format!("--git-dir={}", self.dir.display());
        let run = |sign_in: &[&str], args: &[&str]| {
            let all = [&[dir.as_str()], &SETTINGS[..], sign_in, args].concat();
            let quiet = [("GIT_TERMINAL_PROMPT", "0"), ("LC_ALL", "C")];
            crate::shared::process::run_input_env("git", &all, 120, b"", &quiet)
        };
        let ran = run(&GH, args)?;
        let unsigned = !ran.ok && ran.stderr.contains("could not read Username");
        if !unsigned {
            return Some(ran);
        }
        let by_key = args.iter().map(|arg| {
            let path = arg.strip_prefix("https://bitbucket.org/");
            path.map_or(arg.to_string(), |path| format!("git@bitbucket.org:{path}"))
        });
        let by_key: Vec<String> = by_key.collect();
        run(&[], &by_key.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// `spec` brought here from `url`, and no tag beside it.
    fn bring_ref(&self, url: &str, spec: &str) -> Option<Ran> {
        let flags = ["fetch", "-q", "--no-tags", "--no-write-fetch-head"];
        self.reach(&[&flags[..], &[url, spec]].concat())
    }

    /// The main branch and the marks as `url` has them; git's own words when it cannot be reached, and
    /// plain ones when the host does not show it.
    /// A mark that was moved at the host is refused by git, and the one here stays.
    pub fn fetch(&self, url: &str) -> Result<(), String> {
        let ran = self.bring_ref(url, &format!("+refs/heads/main:{MAIN}"));
        let ran = ran.ok_or("git took too long")?;
        if !ran.ok && unseen(&ran.stderr) {
            return Err(Host::of(url).unseen());
        }
        said(&ran)?;
        if self.way == Way::PullRequests {
            return Ok(());
        }
        self.tidy();
        self.fetch_marks(url)
    }

    /// A fresh join has only the branch so far and no local tags to tidy.
    pub fn fetch_marks(&self, url: &str) -> Result<(), String> {
        // Roles last, so they are never older than the versions they answer for.
        for kind in [APPROVED, ROLES] {
            let ran = self.bring_ref(url, &format!("refs/tags/{kind}*:{MARKS}{kind}*"));
            if !ran.is_some_and(|ran| ran.ok) && !self.has_all(url, kind) {
                return Err(format!("not all of its marks {kind}* could be read"));
            }
        }
        Ok(())
    }

    /// The branch `url` opens with, whatever its name, brought here in the place of the main branch: its
    /// name.
    pub fn look_at(&self, url: &str) -> Result<String, String> {
        let ran = self.reach(&["ls-remote", "--symref", url, "HEAD"]);
        let ran = ran.ok_or("git took too long")?;
        said(&ran)?;
        let branch = ran.stdout.lines().find_map(|line| {
            let name = line.strip_prefix("ref: refs/heads/")?;
            name.strip_suffix("\tHEAD")
        });
        let branch = branch.ok_or("it has no files yet")?;
        let ran = self.bring_ref(url, &format!("+refs/heads/{branch}:{MAIN}"));
        said(&ran.ok_or("git took too long")?)?;
        Ok(branch.to_owned())
    }

    /// Without what is no mark, as `approved-7/x`, which would keep `approved-7` from arriving.
    fn tidy(&self) {
        let refs = self.text(&["for-each-ref", "--format=%(refname)", MARKS]);
        let refs = refs.unwrap_or_default();
        let odd = refs.lines().filter(|name| {
            let name = name.strip_prefix(MARKS).unwrap_or_default();
            [APPROVED, ROLES]
                .iter()
                .any(|kind| name.starts_with(kind) && number(name, kind).is_none())
        });
        for name in odd {
            let _ = self.text(&["update-ref", "-d", name]);
        }
    }

    /// Whether each mark of a kind at `url` is here by its name, so git refused only moved ones.
    fn has_all(&self, url: &str, kind: &str) -> bool {
        let pattern = format!("refs/tags/{kind}*");
        let there = self.reach(&["ls-remote", "--refs", url, &pattern]);
        let Some(there) = there.filter(|ran| ran.ok) else {
            return false;
        };
        let names = there
            .stdout
            .lines()
            .filter_map(|l| l.split_once("\trefs/tags/"));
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

    /// The newest commit of the proposal `number` at `url`, brought here.
    pub fn bring(&self, url: &str, number: u64) -> Option<String> {
        let here = format!("refs/library/proposal-{number}");
        let ran = self.bring_ref(url, &format!("+refs/pull/{number}/head:{here}"))?;
        let id = self.text(&["rev-parse", "--verify", "--quiet", &here]);
        // The commits stay, for as long as someone looks at them.
        let _ = self.text(&["update-ref", "-d", &here]);
        ran.ok.then(|| id.map(|id| id.trim().to_owned()))?
    }

    /// The branch `name` gone at `url`, when all that was ever sent to it is the one commit whose id
    /// starts with `sent`. Git asks the host for that in the same step.
    pub fn unsend_only(&self, url: &str, name: &str, sent: &str) {
        let name = format!("refs/heads/{name}");
        let there = self.reach(&["ls-remote", "--refs", url, &name]);
        let there = there.filter(|ran| ran.ok).map(|ran| ran.stdout);
        let there = there.unwrap_or_default();
        let mut refs = there.lines().filter_map(|line| line.split_once('\t'));
        let Some((id, _)) = refs.find(|(id, at)| *at == name && id.starts_with(sent)) else {
            return;
        };
        let lease = format!("--force-with-lease={name}:{id}");
        let gone = format!(":{name}");
        let _ = self.reach(&["push", "-q", "--no-verify", &lease, url, &gone]);
    }

    /// The branch `name` gone at `url`.
    pub fn unsend(&self, url: &str, name: &str) {
        let _ = self.reach(&[
            "push",
            "-q",
            "--no-verify",
            url,
            &format!(":refs/heads/{name}"),
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gh_s_token_is_given_to_no_other_helper_to_keep() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(crate::shared::state::uuid().unwrap());
        std::fs::create_dir_all(&dir).unwrap();
        let kept = dir.join("kept");
        let helper = format!("!echo \"$1\" >> '{}'; :", kept.display());
        let approve = |sign_in: &[&str]| {
            let mut git = std::process::Command::new("git")
                .args(["-c", &format!("credential.helper={helper}")])
                .args(sign_in)
                .args(["credential", "approve"])
                .env("HOME", &dir)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GH_CONFIG_DIR", &dir)
                .stdin(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap();
            let sign_in = b"protocol=https\nhost=github.com\nusername=a\npassword=b\n\n";
            git.stdin.take().unwrap().write_all(sign_in).unwrap();
            git.wait().unwrap();
            kept.exists()
        };
        assert!(!approve(&GH));
        assert!(approve(&[]));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_an_answer_that_it_is_not_there_is_no_access() {
        for said in [
            "remote: Repository not found.\nfatal: repository 'https://github.com/a/b/' not found",
            "You may not have access to this repository or it no longer exists in this workspace.",
        ] {
            assert!(unseen(said), "{said}");
        }
        for said in [
            "fatal: unable to access 'https://github.com/a/b/': Could not resolve host: github.com",
            "fatal: could not read Username for 'https://github.com'",
            "fatal: unable to access 'https://github.com/a/b/': The requested URL returned error: 502",
        ] {
            assert!(!unseen(said), "{said}");
        }
    }
}
