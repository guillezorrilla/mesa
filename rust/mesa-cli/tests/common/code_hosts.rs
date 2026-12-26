//! A machine with projects at GitHub and Bitbucket, both invented: folders of the machine's home, which
//! its real git reaches by a stand-in for git's own https. That asks git's helpers for a password as
//! the real one does, and takes the one in `hosts/<host>/good`. gh and twg are fakes that print what
//! the real ones do up to the browser, and go on as if the person had finished there.

use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::Value;

use super::Live;
use super::machines::Two;

pub const GITHUB: &str = "https://github.com/login/device";
pub const ATLASSIAN: &str = "https://auth.atlassian.com/oauth/activate?user_code=D841-C7CA";

/// An account is the ending of the `good` file its password is in, and `pebble` with none. A repository with
/// `readers` is for the accounts that file names.
const HTTPS: &str = r#"#!/bin/sh
at=${2#https://}; user=
case "$at" in *@*) user="username=${at%%@*}"; at=${at#*@} ;; esac
host=${at%%/*}
[ ! -f "$HOME/silent" ] || { echo "fatal: unable to access '$2': Operation timed out" >&2; exit 128; }
said=$(printf 'protocol=https\nhost=%s\npath=%s\n%s\n\n' "$host" "${at#*/}" "$user" | git credential fill) || exit 128
account=
for good in "$HOME/hosts/$host"/good*; do
  [ "${said##*password=}" != "$(cat "$good")" ] || { account=${good##*/good}; account=${account#.}; account=${account:-pebble}; }
done
[ -n "$account" ] || { echo "fatal: Authentication failed for '$2'" >&2; exit 128; }
at="$HOME/hosts/$at"; [ -d "$at" ] || at="$at.git"
[ -d "$at" ] && { [ ! -f "$at/readers" ] || grep -qx "$account" "$at/readers"; } || { echo "remote: Repository not found." >&2; exit 128; }
exec git remote-ext "$1" "git %s $at"
"#;

/// Its accounts are files of `gh`, each with its token, and `gh.active` names the active one. The next one that
/// signs in is in `gh.next`.
const GH: &str = r#"in="$HOME/gh"; hosts="$HOME/hosts/github.com"; mkdir -p "$in"
active=$(cat "$HOME/gh.active" 2>/dev/null)
good() { [ -f "$hosts/good.$1" ] && echo "$hosts/good.$1" || echo "$hosts/good"; }
for last; do :; done
case "$1 $2" in
  '--version ') echo 'gh version 2.108.0 (2026-12-01)' ;;
  'auth status')
    [ ! -f "$HOME/gh.slow" ] || sleep 60
    all=; code=0
    for one in "$in"/*; do
      [ -f "$one" ] || continue
      name=${one##*/}; state=success; cmp -s "$one" "$(good "$name")" || { state=error; code=1; }
      [ "$name" = "$active" ] && on=true || on=false
      all="$all${all:+,}{\"state\":\"$state\",\"active\":$on,\"host\":\"github.com\",\"login\":\"$name\"}"
    done
    [ -n "$all" ] || code=1
    [ "$3" = --json ] || exit $code
    [ ! -f "$HOME/gh.old" ] || { echo 'unknown flag: --json' >&2; exit 1; }
    [ -n "$all" ] && echo "{\"hosts\":{\"github.com\":[$all]}}" || { echo '{"hosts":{}}'; exit 0; }
    exit $code ;;
  'auth login')
    test -t 1 && ! test -t 0 || exit 9
    echo "$*" >> "$HOME/gh.log"
    printf '! First copy your one-time code: 3199-BD75\nOpen this URL to continue in your web browser: %s\n' "$(cat "$HOME/gh.page")"
    sleep 1
    [ ! -f "$HOME/refuse" ] || exit 0
    name=$(cat "$HOME/gh.next" 2>/dev/null || echo pebble)
    cp "$(good "$name")" "$in/$name"; echo "$name" > "$HOME/gh.active"
    # Mesa is gone at that very moment.
    [ ! -f "$HOME/crash" ] || kill -9 $PPID ;;
  'auth switch') echo "switch $last" >> "$HOME/gh.log"; echo "$last" > "$HOME/gh.active" ;;
  'auth token') cat "$in/$last" ;;
  'auth logout')
    [ "$last" = github.com ] && last=$active
    rm "$in/$last" && [ "$last" != "$active" ] || ls "$in" | head -1 > "$HOME/gh.active" ;;
  'auth git-credential') [ "$3" != get ] || [ -z "$active" ] || printf 'username=%s\npassword=%s\n' "$active" "$(cat "$in/$active")" ;;
  'api graphql')
    # Whose token it is run with, and for which repository.
    for one in "$in"/*; do [ "$GH_TOKEN" != "$(cat "$one")" ] || active="${one##*/} by token"; done
    # On one line without the query, so in one write: projects are asked at the same time.
    said=; for one in "$@"; do case "$one" in query=*) ;; *) said="$said $one" ;; esac; done
    echo "api $active:$said" >> "$HOME/gh.api"
    echo '{"data":{"viewer":{"login":"pebble"},"repository":{"pullRequests":{"nodes":[]}}}}' ;;
  *) exit 9 ;;
esac
"#;

/// `lacks` names what a token may not do.
const TWG: &str = r#"in="$HOME/twg.in"; key="$HOME/twg.token"; good="$HOME/hosts/bitbucket.org/good"
ask() { printf '◆  %s\n│  ● Y / ○ n\n└\n' "$1"; stty -icanon -echo; [ "$(dd bs=1 count=1 2>/dev/null)" = n ] || exit 7; stty icanon; }
lacks=$(cat "$HOME/lacks" 2>/dev/null)
may() {
  [ "$TWG_BBC_USER" = ada@example.com ] && [ "$TWG_BBC_TOKEN" = "$(cat "$good")" ] || cmp -s "$key" "$good" || { echo '{"ok":false,"error":{"statusCode":401}}'; exit 1; }
  [ "$lacks" != "$1" ] || { printf '{"ok":false,"error":{"statusCode":403}}\n\nError: Access denied.\n'; exit 1; }
}
case "$1 $2" in
  '--version ') echo '1.6.2' ;;
  'whoami '*) [ -f "$in" ] && echo '{"data":{"accountId":"712020:ada"}}' || exit 1 ;;
  'bitbucket inbox') may pullrequest; echo '{"currentUser":{"uuid":"{a-1}"}}' ;;
  'bitbucket workspace') may workspace; [ "$5" = '{a-1}' ] && echo '{"user":{"account_id":"712020:ada"}}' ;;
  'bitbucket pull-requests') may pullrequest; echo '[]' ;;
  'doctor --output')
    there=false; ok=false; user=null; [ -f "$in" ] && there=true && ok=true && user='"ada@example.com"'
    code=200; [ ! -f "$HOME/twg.ended" ] || { ok=false; code=401; }
    status=missing; fine=false
    if [ -n "$TWG_BBC_TOKEN" ]; then
      status=invalid-or-expired; [ "$TWG_BBC_USER" = ada@example.com ] && [ "$TWG_BBC_TOKEN" = "$(cat "$good")" ] && status=valid && fine=true
    elif [ -f "$key" ]; then status=invalid-or-expired; cmp -s "$key" "$good" && status=valid && fine=true; fi
    [ ! -f "$HOME/scopeless" ] || { status='API token without scopes'; fine=false; }
    echo '{"data":{"auth":{"resolved":{"user":'$user',"tokenPresent":'$there'}},"connectivity":{"ok":'$ok',"statusCode":'$code'},"bitbucket":{"status":"'$status'","ok":'$fine'}}}' ;;
  'login ')
    rm -f "$HOME/twg.ended"
    printf '  Visit: %s\n  Code:  D841-C7CA\n' "$(cat "$HOME/twg.page")"
    ask 'Open in browser?'
    if [ -f "$HOME/sites" ]; then
      cat "$HOME/sites"; stty -icanon -echo
      dd bs=1 count=4 2>/dev/null | od -An -tx1 | tr -d ' \n' > "$HOME/typed"
    fi
    touch "$in" ;;
  'setup bitbucket')
    [ -f "$in" ] || { echo 'Skipping Bitbucket setup.'; exit 0; }
    [ -f "$key" ] && cmp -s "$key" "$good" && { echo '  Bitbucket token already configured.'; exit 0; }
    ask 'Open in browser?'; ask 'Read Bitbucket token from clipboard?'
    printf 'Paste Bitbucket token (Enter = skip): '; read -r token
    printf '%s' "$token" > "$HOME/tried"
    if cmp -s "$HOME/tried" "$good"; then mv "$HOME/tried" "$key"
    else rm "$HOME/tried"; echo '  Bitbucket rejected the new token (HTTP 401).'; fi ;;
  'logout ') rm -f "$in" "$key" ;;
  *) exit 9 ;;
esac
"#;

pub struct Hosts {
    pub two: Two,
}

impl Hosts {
    /// The machine's two projects, at these addresses.
    pub fn new(lantern_cove: &str, my_app: &str) -> Hosts {
        let two = Two::new();
        two.mac.tool("open", "echo \"$1\" >> \"$HOME/opened\"\n");
        let there = &two.there;
        there.write("git-exec/git-remote-https", HTTPS);
        super::chmod(&there.home.join("git-exec/git-remote-https"), 0o755);
        // git's own scripts, for a submodule.
        let real = Command::new("git").arg("--exec-path").output().unwrap();
        let real = PathBuf::from(String::from_utf8(real.stdout).unwrap().trim());
        for script in [
            "git-submodule",
            "git-sh-setup",
            "git-sh-i18n",
            "git-sh-i18n--envsubst",
        ] {
            let to = there.home.join("git-exec").join(script);
            std::os::unix::fs::symlink(real.join(script), to).unwrap();
        }
        there.tool("gh", GH);
        there.tool("twg", TWG);
        there.tool(
            "ssh",
            "[ \"$1\" = -G ] && { echo \"hostname $3\" | tr A-Z a-z; exit 0; }\necho 'git@host: Permission denied (publickey).' >&2\nexit 255\n",
        );
        there.write("gh.page", GITHUB);
        there.write("twg.page", ATLASSIAN);
        let hosts = Hosts { two };
        std::fs::remove_file(hosts.there().home.join(".gitconfig")).unwrap();
        for host in ["github.com", "bitbucket.org"] {
            hosts.good(host, "g00d-secret");
            hosts.repository(&format!("{host}/tide/cove"), &[]);
        }
        for (project, remote) in [("lantern-cove", lantern_cove), ("my-app", my_app)] {
            let folder = hosts.folder(project);
            hosts
                .there()
                .git(&folder, &["remote", "add", "origin", remote]);
        }
        // Every mesa and git there reaches these hosts and none of this computer's settings.
        let env: String = hosts
            .git_env()
            .map(|(key, value)| format!("export {key}='{value}'\n"))
            .concat();
        let mesa = env!("CARGO_BIN_EXE_mesa");
        hosts.there().tool(
            "mesa",
            &format!("{env}. \"$HOME/more-env\"\nexec {mesa} \"$@\"\n"),
        );
        hosts.there().write("more-env", "");
        hosts
    }

    pub fn there(&self) -> &Live {
        &self.two.there
    }

    fn git_env(&self) -> [(&'static str, String); 2] {
        let exec = self.there().home.join("git-exec");
        [
            ("GIT_CONFIG_NOSYSTEM", "1".to_owned()),
            ("GIT_EXEC_PATH", exec.display().to_string()),
        ]
    }

    /// What `host` takes from now on.
    pub fn good(&self, host: &str, secret: &str) {
        self.there().write(&format!("hosts/{host}/good"), secret);
    }

    /// A repository, `github.com/tide/cove`, for `readers` alone when there are some.
    pub fn repository(&self, at: &str, readers: &[&str]) {
        let folder = self.there().home.join(format!("hosts/{at}.git"));
        if !folder.exists() {
            std::fs::create_dir_all(&folder).unwrap();
            self.there()
                .git(&folder, &["init", "-q", "--bare", "-b", "main"]);
        }
        if !readers.is_empty() {
            let readers = readers.join("\n") + "\n";
            std::fs::write(folder.join("readers"), readers).unwrap();
        }
    }

    pub fn folder(&self, project: &str) -> PathBuf {
        let list = self.there().json(&["projects", "--json"], &[]);
        let all = list["data"].as_array().unwrap();
        let one = all.iter().find(|p| p["name"] == project).unwrap();
        one["path"].as_str().unwrap().into()
    }

    /// `line` in a shell of the machine's person, in the project's folder: `-c`, or `-lc` for one that logs in.
    pub fn shell(&self, how: &str, project: &str, line: &str) -> Output {
        Command::new("/bin/sh")
            .args([how, line])
            .current_dir(self.folder(project))
            .env_clear()
            .envs(self.there().env())
            .envs(self.git_env())
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .unwrap()
    }

    /// Commits and pushes with plain git in both kinds of shell.
    pub fn pushes(&self, project: &str) {
        for how in ["-c", "-lc"] {
            let line = "git -c user.name=Ada -c user.email=ada@example.com commit -q --allow-empty -m 'Read the tide' && git push -q origin HEAD:NAME && git pull -q origin NAME";
            let line = line.replace("NAME", project);
            let ran = self.shell(how, project, &line);
            assert!(ran.status.success(), "{project} {how}: {ran:?}");
        }
    }

    /// `mesa machines code tide <args>` from the Mac.
    pub fn code(&self, args: &[&str]) -> Value {
        let args = [&["machines", "code", "tide"], args, &["--json"]].concat();
        self.two.mac.said(&args, "", &[])
    }

    /// What the Mac says of `project`.
    pub fn project(&self, project: &str) -> Value {
        let said = self.code(&[]);
        let hosts = said["data"]["hosts"].as_array().unwrap();
        let mut all = hosts.iter().flat_map(|h| h["projects"].as_array().unwrap());
        let one = all.find(|p| p["name"] == project);
        one.unwrap_or_else(|| panic!("no {project}: {said}"))
            .clone()
    }

    pub fn host(&self, id: &str) -> Value {
        let said = self.code(&[]);
        let hosts = said["data"]["hosts"]
            .as_array()
            .unwrap_or_else(|| panic!("{said}"));
        let host = hosts.iter().find(|h| h["id"] == id);
        host.unwrap_or_else(|| panic!("no {id}: {said}")).clone()
    }
}
