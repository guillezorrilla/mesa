//! A company with a library, for the cases of `mesa library`: a git repository on this Mac in the host's
//! place, its people with keys made in memory, and fakes of what a person's Mac uses: gh, the Secure
//! Enclave and ssh-keygen.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use super::Live;
use super::touch::{Touch, base64};

pub const EVE: &str = "Eve <5+eve@users.noreply.github.com>";
pub const GH_ME: &str = "#!/bin/sh\necho '{\"id\": [me], \"login\": \"x\"}'\n";
pub const URL: &str = "https://github.com/lantern-cove/library";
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
        let body = base64(body.to_string().as_bytes());
        let body = body
            .trim_end_matches('=')
            .replace('+', "-")
            .replace('/', "_");
        format!("mesa://library#{body}")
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

/// gh for the API alone: each call is a line in `log`, and its answer is the file with its name,
/// `<METHOD> <path>` with `_` for what is no letter or digit. A file that starts with `!` is a
/// refusal, one that starts with `#!` runs, one that is not there is a 404, and what changes something is answered with `{}`.
const GH: &str = r#"#!/bin/sh
D='[dir]'
[ "$1" = api ] || exit 1
shift; method=GET; path=; body=
while [ $# -gt 0 ]; do case "$1" in
  -X) method=$2; shift 2 ;;
  --jq) shift 2 ;;
  --paginate) shift ;;
  --input) body=$(cat); shift 2 ;;
  *) path=$1; shift ;;
esac; done
echo "$method $path $body" >> "$D/log"
file="$D/$method $(printf %s "$path" | tr -c 'A-Za-z0-9' _)"
if [ ! -f "$file" ]; then
  [ "$method" = GET ] || { echo '{"id": 1}'; exit 0; }
  echo 'gh: Not Found (HTTP 404)' >&2; exit 1
fi
if [ "$(head -c 2 "$file")" = '#!' ]; then exec sh "$file"; fi
if [ "$(head -c 1 "$file")" = '!' ]; then tail -c +2 "$file" >&2; exit 1; fi
cat "$file"
"#;
/// The Secure Enclave's keys as lines of `keys`, and what was asked of it in `log`.
const ENCLAVE: &str = r#"#!/bin/sh
D='[dir]'
echo "sc_auth $*" >> "$D/log"
case "$1" in
  list-ctk-identities) echo 'Key Type Public Key Hash Prot Label'; cat "$D/keys" 2>/dev/null; exit 0 ;;
  create-ctk-identity) [ -f "$D/no-touch-id" ] && exit 1
    echo "p-256-ne 00000000000000000000000000000000000000A1 bio $3 YES" >> "$D/keys" ;;
  delete-ctk-identity) : > "$D/keys" ;;
esac
"#;
/// ssh-keygen with the key in `touch`: this test's own binary signs, in `signs_as_ssh_keygen`.
const KEYGEN: &str = r#"#!/bin/sh
D='[dir]'
echo "ssh-keygen $*" >> "$D/log"
case "$*" in
  *' -K '*) echo handle > id_ecdsa_sk_rk_mesa; cp "$D/touch.pub" id_ecdsa_sk_rk_mesa.pub ;;
  '-Y sign '*) cat > "$D/text"
    [ -f "$D/no-touch" ] && exit 255
    [ -f "$D/on-sign" ] && sh "$D/on-sign"
    MESA_FAKE_SIGN="$D" MESA_FAKE_NAMESPACE="$4" '[exe]' --exact common::company::signs_as_ssh_keygen >/dev/null 2>&1
    cat "$D/signature" ;;
esac
"#;

#[test]
fn signs_as_ssh_keygen() {
    let Some(dir) = std::env::var_os("MESA_FAKE_SIGN").map(PathBuf::from) else {
        return;
    };
    let namespace = std::env::var("MESA_FAKE_NAMESPACE").unwrap();
    let touch = Touch::of(std::fs::read(dir.join("touch")).unwrap());
    let text = std::fs::read(dir.join("text")).unwrap();
    let signature = touch.sign(&text, &namespace, 1);
    std::fs::write(dir.join("signature"), signature).unwrap();
}

/// twg: each call is a line in `twg-log`; its answer is the file of its first words, and one without is
/// refused.
const TWG: &str = r#"#!/bin/sh
D='[dir]'
echo "$*" >> "$D/twg-log"
case "$1 $2" in 'bitbucket repo'|'bitbucket pull-requests') name="$2-$3" ;; *) name=$1 ;; esac
[ "$3" = branch-restriction ] && name=rules
[ -f "$D/$name" ] || { echo "$name: not found" >&2; exit 1; }
cat "$D/$name"
"#;

impl Company {
    /// An empty repository at `url`, in a folder of the case.
    pub fn hosts(&self, url: &str) {
        let folder = self.live.root.join(url.rsplit('/').next().unwrap());
        let folder = folder.with_extension("git").display().to_string();
        self.git(&["init", "-q", "--bare", "-b", "main", &folder]);
        let config = self.live.read(".gitconfig");
        let rewrite = format!("[url \"{folder}\"]\n\tinsteadOf = {url}\n");
        self.live.write(".gitconfig", &(config + &rewrite));
    }

    /// This Mac has twg, signed in as Ada, with an empty private repository made there when asked.
    pub fn has_twg(&self) {
        let dir = self.fakes();
        std::fs::create_dir_all(&dir).unwrap();
        self.live
            .tool("twg", &TWG.replace("[dir]", dir.to_str().unwrap()));
        let me = json!({"data": {"accountId": "557058:ada", "name": "Ada <Pebble>"}});
        self.twg_says("whoami", me);
        self.twg_says("repo-create", json!({}));
        self.twg_says("repo-get", json!({"is_private": true}));
        self.twg_says("rules", json!([]));
        self.twg_says("pull-requests-query", json!([]));
    }

    pub fn twg_says(&self, call: &str, answer: Value) {
        std::fs::write(self.fakes().join(call), answer.to_string()).unwrap();
    }

    pub fn twg_asked(&self) -> String {
        std::fs::read_to_string(self.fakes().join("twg-log")).unwrap_or_default()
    }

    pub fn fakes(&self) -> PathBuf {
        self.live.root.join("fakes")
    }

    /// This Mac is `login`'s from now on, with their account at GitHub and `touch` in its enclave.
    pub fn sits(&self, id: u64, login: &str, touch: &Touch) {
        let dir = self.fakes();
        std::fs::create_dir_all(&dir).unwrap();
        let exe = std::env::current_exe().unwrap();
        for (name, script) in [("gh", GH), ("sc_auth", ENCLAVE), ("ssh-keygen", KEYGEN)] {
            let script = script.replace("[dir]", dir.to_str().unwrap());
            self.live
                .tool(name, &script.replace("[exe]", exe.to_str().unwrap()));
        }
        let account = json!({"id": id, "login": login, "plan": {"name": "team"}}).to_string();
        self.answers("GET user", &account);
        self.answers(&format!("GET users/{login}"), &account);
        self.answers(&format!("GET user/{id}"), &account);
        let about = "GET repos/lantern-cove/library";
        if !dir.join(named(about)).exists() {
            self.answers(
                about,
                r#"{"private": true, "owner": {"type": "Organization"}}"#,
            );
        }
        for (id, login) in [(7, "ada"), (8, "bo"), (9, "cy")] {
            let account = json!({"id": id, "login": login}).to_string();
            if !dir.join(named(&format!("GET user/{id}"))).exists() {
                self.answers(&format!("GET user/{id}"), &account);
            }
        }
        for list in [
            "collaborators",
            "invitations",
            &format!("commits/{}/comments", self.start),
        ] {
            let path = format!("GET repos/lantern-cove/library/{list}?per_page=100");
            if !self.fakes().join(named(&path)).exists() {
                self.answers(&path, "");
            }
        }
        std::fs::write(dir.join("touch"), &touch.kept).unwrap();
        std::fs::write(dir.join("touch.pub"), format!("{} ssh:\n", touch.text())).unwrap();
    }

    /// What git at the host does right before it merges (`on-merge`), or before this Mac signs (`on-sign`).
    pub fn meanwhile(&self, when: &str, git: &str) {
        let host = self.live.root.join("host.git");
        let line = format!("git --git-dir '{}' {git}\n", host.display());
        std::fs::write(self.fakes().join(when), line).unwrap();
    }

    /// This Mac is `login`'s, whose key it made already.
    pub fn at(&self, id: u64, login: &str, touch: &Touch) {
        self.sits(id, login, touch);
        self.has_key(touch);
    }

    /// The key this Mac already made.
    pub fn has_key(&self, touch: &Touch) {
        let at = |name: &str| format!(".mesa/default/library-key/{name}");
        self.live.write(&at("key"), "handle\n");
        self.live
            .write(&at("key.pub"), &format!("{} ssh:\n", touch.text()));
        self.live.write(&at("id"), &"A".repeat(40));
        self.enclave("bio");
    }

    /// The enclave holds the key of `has_key`, which asks for `protection` before it signs.
    pub fn enclave(&self, protection: &str) {
        let row = format!("p-256-ne {} {protection} mesa mesa YES\n", "A".repeat(40));
        std::fs::write(self.fakes().join("keys"), row).unwrap();
    }

    /// The file with the answer to `call`.
    pub fn answer(&self, call: &str) -> PathBuf {
        self.fakes().join(named(call))
    }

    pub fn answers(&self, call: &str, text: &str) {
        std::fs::write(self.answer(call), text).unwrap();
    }

    /// `commit` is the open proposal `number` at the host, which rebases it onto main when it is merged.
    pub fn offered(&self, number: u32, commit: &str) {
        let to = format!("{commit}:refs/pull/{number}/head");
        self.git(&["push", "-q", "-f", "origin", &to]);
        let pull = |state: &str, merged: Value| json!({"number": number, "head": {"sha": commit}, "state": state, "merged_at": merged, "merge_commit_sha": "NEW", "base": {"ref": "main"}});
        let path = format!("repos/lantern-cove/library/pulls/{number}");
        let open = pull("open", Value::Null).to_string();
        self.answers(&format!("GET {path}"), &open);
        self.answers(
            "GET repos/lantern-cove/library/pulls?per_page=100",
            &format!("{open}\n"),
        );
        let merged = pull("closed", json!("2026-12-21T10:00:00Z")).to_string();
        let (host, fakes) = (self.live.root.join("host.git"), self.fakes());
        let hook = fakes.join("on-merge");
        let one = fakes.join(named(&format!("GET {path}")));
        let all = fakes.join(named("GET repos/lantern-cove/library/pulls?per_page=100"));
        let script = format!(
            r#"#!/bin/sh
export GIT_DIR='{}' GIT_AUTHOR_NAME=Host GIT_AUTHOR_EMAIL=h@x.example GIT_COMMITTER_NAME=Host GIT_COMMITTER_EMAIL=h@x.example
[ -f '{}' ] && sh '{}'
tree=$(git merge-tree --write-tree --merge-base={commit}^ main {commit}) || exit 1
new=$(git log -1 --format=%B {commit} | git commit-tree "$tree" -p main)
git update-ref refs/heads/main "$new"
echo '{merged}' | sed "s/NEW/$new/" > '{}'; : > '{}'
echo "{{\"sha\": \"$new\", \"merged\": true}}"
"#,
            host.display(),
            hook.display(),
            hook.display(),
            one.display(),
            all.display()
        );
        self.answers(&format!("PUT {path}/merge"), &script);
    }

    /// What was asked of gh, the enclave and ssh-keygen since the last look.
    pub fn asked(&self) -> String {
        let log = self.fakes().join("log");
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let _ = std::fs::remove_file(log);
        text
    }

    /// The error of a call that must be refused.
    pub fn refuses(&self, args: &[&str]) -> String {
        let said = self.live.said(&[args, &["--json"]].concat(), "", &[]);
        assert_eq!(said["ok"], false, "{args:?}: {said}");
        said["error"]["message"].as_str().unwrap().to_owned()
    }
}

/// The file with the answer to `<METHOD> <path>`.
fn named(call: &str) -> String {
    let (method, path) = call.split_once(' ').unwrap();
    let plain = |c: char| if c.is_ascii_alphanumeric() { c } else { '_' };
    format!("{method} {}", path.chars().map(plain).collect::<String>())
}
