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

const HTTPS: &str = r#"#!/bin/sh
at=${2#https://}; user=
case "$at" in *@*) user="username=${at%%@*}"; at=${at#*@} ;; esac
host=${at%%/*}
said=$(printf 'protocol=https\nhost=%s\n%s\n\n' "$host" "$user" | git credential fill) || exit 128
[ "${said##*password=}" = "$(cat "$HOME/hosts/$host/good")" ] || { echo "fatal: Authentication failed for '$2'" >&2; exit 128; }
[ -d "$HOME/hosts/$at" ] || { echo "remote: Repository not found." >&2; exit 128; }
exec git remote-ext "$1" "git %s $HOME/hosts/$at"
"#;

const GH: &str = r#"in="$HOME/gh.in"; good="$HOME/hosts/github.com/good"
case "$1 $2" in
  '--version ') echo 'gh version 2.108.0 (2026-12-01)' ;;
  'auth status')
    [ -f "$in" ] || { echo '{"hosts":{}}'; exit 0; }
    state=success; cmp -s "$in" "$good" || state=error
    echo '{"hosts":{"github.com":[{"state":"'$state'","active":true,"host":"github.com","login":"pebble"}]}}' ;;
  'auth login')
    test -t 1 && ! test -t 0 || exit 9
    echo "$*" >> "$HOME/gh.log"
    printf '! First copy your one-time code: 3199-BD75\nOpen this URL to continue in your web browser: %s\n' "$(cat "$HOME/gh.page")"
    sleep 1
    [ -f "$HOME/refuse" ] || cp "$good" "$in" ;;
  'auth logout') rm "$in" ;;
  'auth git-credential') [ "$3" != get ] || printf 'username=pebble\npassword=%s\n' "$(cat "$in")" ;;
  *) exit 9 ;;
esac
"#;

const TWG: &str = r#"in="$HOME/twg.in"; key="$HOME/twg.token"; good="$HOME/hosts/bitbucket.org/good"
ask() { printf '◆  %s\n│  ● Y / ○ n\n└\n' "$1"; stty -icanon -echo; [ "$(dd bs=1 count=1 2>/dev/null)" = n ] || exit 7; stty icanon; }
case "$1 $2" in
  '--version ') echo '1.6.2' ;;
  'doctor --output')
    there=false; ok=false; [ -f "$in" ] && there=true && ok=true
    status=missing; fine=false
    [ -f "$key" ] && { status=invalid; cmp -s "$key" "$good" && status=ok && fine=true; }
    echo '{"data":{"auth":{"resolved":{"user":"ada@example.com","tokenPresent":'$there'}},"connectivity":{"ok":'$ok'},"bitbucket":{"status":"'$status'","ok":'$fine'}}}' ;;
  'login ')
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
        there.tool("gh", GH);
        there.tool("twg", TWG);
        there.tool(
            "ssh",
            "[ \"$1\" = -G ] && { echo \"hostname $3\"; exit 0; }\necho 'git@host: Permission denied (publickey).' >&2\nexit 255\n",
        );
        there.write("gh.page", GITHUB);
        there.write("twg.page", ATLASSIAN);
        let hosts = Hosts { two };
        std::fs::remove_file(hosts.there().home.join(".gitconfig")).unwrap();
        for host in ["github.com", "bitbucket.org"] {
            hosts.good(host, "g00d-secret");
            let repo = hosts
                .there()
                .home
                .join(format!("hosts/{host}/tide/cove.git"));
            std::fs::create_dir_all(&repo).unwrap();
            hosts
                .there()
                .git(&repo, &["init", "-q", "--bare", "-b", "main"]);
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

    pub fn host(&self, id: &str) -> Value {
        let said = self.code(&[]);
        let hosts = said["data"]["hosts"]
            .as_array()
            .unwrap_or_else(|| panic!("{said}"));
        let host = hosts.iter().find(|h| h["id"] == id);
        host.unwrap_or_else(|| panic!("no {id}: {said}")).clone()
    }
}
