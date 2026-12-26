//! What a person's Mac uses, faked for the cases of `mesa library`: gh, twg, the Secure Enclave and
//! ssh-keygen. Each answers from files of the case and logs what it was asked.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::super::touch::Touch;
use super::{Company, LINK, REPO};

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
    MESA_FAKE_SIGN="$D" MESA_FAKE_NAMESPACE="$4" '[exe]' --exact common::company::fakes::signs_as_ssh_keygen >/dev/null 2>&1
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

/// twg: each call is a line in `twg-log`; its answer is the file of its first words. One that starts with
/// `!` is a refusal, and so is one that is not there.
const TWG: &str = r#"#!/bin/sh
D='[dir]'
echo "$*" >> "$D/twg-log"
case "$1 $2" in 'bitbucket repo'|'bitbucket pull-requests') name="$2-$3" ;; *) name=$1 ;; esac
[ "$3" = branch-restriction ] && name=rules
[ -f "$D/$name" ] || { echo "$name: not found" >&2; exit 1; }
if [ "$(head -c 1 "$D/$name")" = '!' ]; then tail -c +2 "$D/$name" >&2; exit 1; fi
cat "$D/$name"
if grep -q '"partial":true' "$D/$name"; then exit 3; fi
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
        let about = format!("GET {REPO}");
        if !dir.join(named(&about)).exists() {
            self.answers(
                &about,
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
            let path = format!("GET {REPO}/{list}?per_page=100");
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

    /// While the host is asked `call`, in words that have `about`, the person's own command makes `from`
    /// `to` in `file` of the profile.
    pub fn answered_during(&self, call: &str, about: &str, file: &str, (from, to): (&str, &str)) {
        let answer = std::fs::read_to_string(self.answer(call)).unwrap();
        let file = self.live.home.join(".mesa/default").join(file);
        let (file, log) = (file.display(), self.fakes().join("log"));
        let script = format!(
            "#!/bin/sh\nif tail -1 '{}' | grep -q '{about}'; then sed 's/{from}/{to}/' '{file}' > '{file}.new' && mv '{file}.new' '{file}'; fi\ncat <<'END'\n{answer}\nEND\n",
            log.display()
        );
        self.answers(call, &script);
    }

    /// `commit` is the open proposal `number` at the host, which rebases it onto main when it is merged.
    pub fn offered(&self, number: u32, commit: &str) {
        let to = format!("{commit}:refs/pull/{number}/head");
        self.git(&["push", "-q", "-f", "origin", &to]);
        let pull = |state: &str, merged: Value| json!({"number": number, "head": {"sha": commit}, "state": state, "merged_at": merged, "merge_commit_sha": "NEW", "base": {"ref": "main"}});
        let path = format!("{REPO}/pulls/{number}");
        let open = pull("open", Value::Null).to_string();
        self.answers(&format!("GET {path}"), &open);
        let pulls = format!("GET {REPO}/pulls?per_page=100");
        self.answers(&pulls, &format!("{open}\n"));
        let merged = pull("closed", json!("2026-12-21T10:00:00Z")).to_string();
        let (host, fakes) = (self.live.root.join("host.git"), self.fakes());
        let hook = fakes.join("on-merge");
        let one = fakes.join(named(&format!("GET {path}")));
        let all = fakes.join(named(&pulls));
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

    /// `commit`, the newest one here, taken off this branch and open at the host as proposal 12.
    pub fn proposed(&self, commit: &str) {
        self.git(&["reset", "-q", "--hard", "HEAD^"]);
        self.offered(12, commit);
    }

    /// The host makes pull request 12, at LINK, of what is sent.
    pub fn takes_pulls(&self) {
        let pull = json!({"number": 12, "html_url": LINK}).to_string();
        self.answers(&format!("POST {REPO}/pulls"), &pull);
    }

    /// What was asked of gh, the enclave and ssh-keygen since the last look.
    pub fn asked(&self) -> String {
        let log = self.fakes().join("log");
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let _ = std::fs::remove_file(log);
        text
    }

    /// The error of a call that must be refused.
    pub fn error(&self, args: &[&str]) -> Value {
        let said = self.live.said(&[args, &["--json"]].concat(), "", &[]);
        assert_eq!(said["ok"], false, "{args:?}: {said}");
        said["error"].clone()
    }

    /// Its message.
    pub fn refuses(&self, args: &[&str]) -> String {
        self.error(args)["message"].as_str().unwrap().to_owned()
    }
}

/// The file with the answer to `<METHOD> <path>`.
fn named(call: &str) -> String {
    let (method, path) = call.split_once(' ').unwrap();
    let plain = |c: char| if c.is_ascii_alphanumeric() { c } else { '_' };
    format!("{method} {}", path.chars().map(plain).collect::<String>())
}
