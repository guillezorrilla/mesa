//! A company with a library, for the cases of `mesa library`: a git repository on this Mac in the host's
//! place, and its people with keys made in memory.

mod fakes;

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use super::Live;
use super::identity::encode;
use super::touch::{Touch, base64};

pub const EVE: &str = "Eve <5+eve@users.noreply.github.com>";
pub const GH_ME: &str = "#!/bin/sh\necho '{\"id\": [me], \"login\": \"x\"}'\n";
pub const URL: &str = "https://github.com/lantern-cove/library";
pub const REPO: &str = "repos/lantern-cove/library";
pub const LINK: &str = "https://github.com/lantern-cove/library/pull/12";
pub const SKILL: &str = "skills/tide-check/SKILL.md";
pub const ADA: &str = "Ada <7+ada@users.noreply.github.com>";
pub const BO: &str = "Bo <8+bo@users.noreply.github.com>";
pub const CY: &str = "Cy <9+cy@users.noreply.github.com>";

/// The company's repository, and a clone that the people of the tests share.
pub struct Company {
    pub live: Live,
    pub work: PathBuf,
    pub ada: Touch,
    pub cy: Touch,
    pub bo: Touch,
    pub start: String,
}

pub fn skill(body: &str) -> String {
    format!("---\nname: tide-check\ndescription: Says whether a tide is safe\n---\n{body}\n")
}

impl Company {
    pub fn new() -> Company {
        let mut company = Company::empty();
        let people = company.people(&company.bo_line());
        let start = [
            ("library.yaml", "version: 1\nname: Lantern Cove\n"),
            ("people", people.as_str()),
            (SKILL, &skill("Add 0.3 m.")),
        ];
        company.start = company.push(CY, "Start the library", &start);
        company
    }

    /// This Mac is in it as Cy, an admin, with Cy's key.
    pub fn at_cys() -> Company {
        let company = Company::new();
        company.join();
        company.at(9, "cy", &company.cy);
        company
    }

    /// One without people of its own, whose host's merges decide.
    pub fn merged() -> Company {
        let mut company = Company::empty();
        let start = [
            ("library.yaml", "version: 1\nname: Lantern Cove\n"),
            (SKILL, &skill("Add 0.3 m.")),
        ];
        company.start = company.merge("Start the library", &start);
        company
    }

    /// Its repository without a commit.
    pub fn empty() -> Company {
        let live = Live::new();
        let (host, work) = (live.root.join("host.git"), live.root.join("work"));
        let rewrite = format!("[url \"{}\"]\n\tinsteadOf = {URL}\n", host.display());
        live.write(".gitconfig", &rewrite);
        let company = Company {
            live,
            work,
            ada: Touch::new(),
            cy: Touch::new(),
            bo: Touch::new(),
            start: String::new(),
        };
        std::fs::create_dir_all(&company.work).unwrap();
        company.git(&["init", "-q", "--bare", "-b", "main", host.to_str().unwrap()]);
        company.git(&["init", "-q", "-b", "main"]);
        company.git(&["remote", "add", "origin", URL]);
        company
    }

    /// Ada, the owner, Cy, an admin, and `more`.
    pub fn people(&self, more: &str) -> String {
        format!(
            "7 ada owner {}\n9 cy admin+7 {}\n{more}",
            self.ada.text(),
            self.cy.text()
        )
    }

    /// Bo, a member.
    pub fn bo_line(&self) -> String {
        format!("8 bo member+7 {}\n", self.bo.text())
    }

    pub fn git_in(&self, args: &[&str], input: &str) -> String {
        let mut child = Command::new("git")
            .args(args)
            .current_dir(&self.work)
            .env_clear()
            .envs(self.live.env())
            .envs([
                ("GIT_AUTHOR_NAME", "Host"),
                ("GIT_AUTHOR_EMAIL", "host@lantern.example"),
                ("GIT_COMMITTER_NAME", "Host"),
                ("GIT_COMMITTER_EMAIL", "host@lantern.example"),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.as_bytes()).unwrap();
        drop(stdin);
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    pub fn git(&self, args: &[&str]) -> String {
        self.git_in(args, "")
    }

    /// A git command in the host's repository.
    pub fn at_host(&self, args: &[&str]) -> String {
        let host = format!("--git-dir={}", self.live.root.join("host.git").display());
        self.git(&[&[&*host], args].concat())
    }

    /// One commit of `files` by `author`, who signed it if they are Ada, Bo or Cy, not pushed.
    pub fn commit(&self, author: &str, title: &str, files: &[(&str, &str)]) -> String {
        let stranger = Touch::new();
        let key = match author {
            ADA => &self.ada,
            BO => &self.bo,
            CY => &self.cy,
            _ => &stranger,
        };
        self.write(files);
        self.sign(author, key, title)
    }

    pub fn write(&self, files: &[(&str, &str)]) {
        for (path, text) in files {
            let at = self.work.join(path);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, text).unwrap();
        }
        self.git(&["add", "-A", "-f"]);
    }

    /// What is staged as one commit of `author`, proposed with `key`.
    pub fn sign(&self, author: &str, key: &Touch, title: &str) -> String {
        let mut message = title.to_owned();
        if !self.start.is_empty() {
            let id = author.split(['<', '+']).nth(1).unwrap();
            let once = base64(&Touch::new().text().as_bytes()[90..120]);
            let tree = self.git(&["write-tree"]);
            let [before, after] = ["HEAD", &tree].map(|t| self.files(t));
            let only = |these: &[Value], those: &[Value]| -> Vec<Value> {
                let only = these.iter().filter(|f| !those.contains(f));
                only.cloned().collect()
            };
            let (out, put) = (only(&before, &after), only(&after, &before));
            let text = json!([1, self.start, id, once, title, out, put]).to_string();
            let signature = key.sign(text.as_bytes(), "mesa-proposal", 1);
            let lines = signature.lines().filter(|l| !l.starts_with('-'));
            let signature: String = lines.collect();
            message = format!("{title}\n\nMesa-Proposal: {id} {once} {signature}");
        }
        let args = ["commit", "-q", "--allow-empty", "--author", author, "-m"];
        self.git(&[&args[..], &[&message]].concat());
        self.git(&["rev-parse", "HEAD"])
    }

    /// Each file of `tree`: its path, mode and blob.
    pub fn files(&self, tree: &str) -> Vec<Value> {
        let listed = self.git(&["ls-tree", "-r", "--full-tree", tree]);
        let file = |line: &str| {
            let (about, path) = line.split_once('\t').unwrap();
            let about: Vec<&str> = about.split(' ').collect();
            json!([path, about[0], about[2]])
        };
        listed.lines().map(file).collect()
    }

    pub fn push(&self, author: &str, title: &str, files: &[(&str, &str)]) -> String {
        self.commit(author, title, files);
        self.pushed()
    }

    /// `files` in the host's main branch, in a commit nobody signed.
    pub fn merge(&self, title: &str, files: &[(&str, &str)]) -> String {
        self.write(files);
        let commit = [
            "commit",
            "-q",
            "--allow-empty",
            "--author",
            ADA,
            "-m",
            title,
        ];
        self.git(&commit);
        self.pushed()
    }

    /// The host's main branch is this one now: its commit.
    pub fn pushed(&self) -> String {
        self.git(&["push", "-q", "-f", "origin", "main"]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// `commit` marked `approved-<n>` in a mark that says `named`, signed by `sign`.
    pub fn mark(&self, n: u32, named: u32, commit: &str, sign: impl Fn(&[u8]) -> String) {
        let (tag, named) = (format!("approved-{n}"), format!("approved-{named}"));
        self.tag(&tag, &named, commit, "Yes\n", sign);
    }

    /// The tag `name` pushed, whose object says `named`, `commit` and `message`: the object's id.
    pub fn tag(
        &self,
        name: &str,
        named: &str,
        commit: &str,
        message: &str,
        sign: impl Fn(&[u8]) -> String,
    ) -> String {
        let tagger = "A <a@lantern.example> 1766000000 +0000";
        let text =
            format!("object {commit}\ntype commit\ntag {named}\ntagger {tagger}\n\n{message}");
        let text = format!("{text}{}", sign(text.as_bytes()));
        let tag = self.git_in(&["hash-object", "-t", "tag", "-w", "--stdin"], &text);
        self.git(&["push", "-q", "origin", &format!("{tag}:refs/tags/{name}")]);
        tag
    }

    /// The change of roles `n` to `people`, made when `at` was the newest version: its mark's id.
    pub fn roles(&self, n: u32, after: &str, at: (u32, &str), people: &str, by: &Touch) -> String {
        let name = format!("roles-{n}");
        let message = format!("after {after}\nat {} {}\n{people}", at.0, at.1);
        self.tag(&name, &name, &self.start, &message, |text| {
            by.sign(text, "git", 1)
        })
    }

    /// The mark `n` by which `by` takes `what` back to the version `to`.
    pub fn take_back(&self, n: u32, last: &str, (what, to): (&str, u32), by: &Touch) {
        let name = format!("approved-{n}");
        let message = format!("take back {what}\nto {to}\n");
        self.tag(&name, &name, last, &message, |text| by.sign(text, "git", 1));
    }

    /// This Mac's state after a look, whose version must be `number`.
    pub fn takes(&self, number: u32) -> Value {
        let state = self.mesa(&["library", "take"]);
        assert_eq!(state["version"]["number"], number, "{state}");
        state
    }

    /// The titles of the library's notices in the Inbox, the newest first.
    pub fn told(&self) -> Vec<String> {
        let all = self.mesa(&["notifications"]);
        let all = all.as_array().unwrap().iter();
        all.filter(|n| n["kind"] == "library")
            .map(|n| n["title"].as_str().unwrap().to_owned())
            .collect()
    }

    pub fn approve(&self, n: u32, commit: &str, by: &Touch) {
        self.mark(n, n, commit, |text| by.sign(text, "git", 1));
    }

    pub fn invitation(&self, start: &str) -> String {
        Company::invitation_to(URL, start)
    }

    /// An invitation anyone could make, to any address.
    pub fn invitation_to(url: &str, start: &str) -> String {
        let body =
            json!({"v": 1, "url": url, "start": start, "name": "Lantern Cove", "from": "cy"});
        format!("mesa://library#{}", encode(body.to_string().as_bytes()))
    }

    pub fn mesa(&self, args: &[&str]) -> Value {
        self.live.json(&[args, &["--json"]].concat(), &[])["data"].clone()
    }

    pub fn join(&self) -> Value {
        self.mesa(&["library", "join", &self.invitation(&self.start), "--yes"])
    }

    /// What this Mac's Skill says now.
    pub fn says(&self) -> String {
        self.live
            .read(".mesa/default/library/skills/tide-check/SKILL.md")
    }
}

impl Company {
    /// The newest commit here made again with a letter in its author's name that is Latin-1: its id.
    pub fn in_latin1(&self) -> String {
        let again = "alias.again=!git cat-file commit HEAD | LC_ALL=C sed \"s/^author [A-Z]/author $(printf '\\351')/\" | git hash-object -t commit -w --stdin";
        let id = self.git(&["-c", again, "again"]);
        self.git(&["reset", "-q", "--hard", &id]);
        id
    }
}
