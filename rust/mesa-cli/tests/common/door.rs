//! A computer nobody has connected yet (ADR-0055), behind a fake `ssh` that keeps OpenSSH's own rules: whose key
//! it answers with, who may sign in and how, and what it asks of its askpass. Commands then run there in
//! another invented home through a shell, as sshd would.

use serde_json::Value;

use super::{Live, systemd};

pub const TO: &str = "tide@tide.example";
pub const PASSWORD: &str = "low tide at six";
/// The key it answers with, and another.
pub const KEY: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhscHR4f";
pub const PRINT: &str = "SHA256:ZkAslGjFiUHdGf/WUL8rQvkib4PTvQatUV0OUQSncCA";
pub const OTHER_KEY: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIB8eHRwbGhkYFxYVFBMSERAPDg0MCwoJCAcGBQQDAgEA";

const SSH: &str = r#"printf '%s\n' "$*" >> "$HOME/ssh.log"
door() { cat "$HOME/door.$1" 2>/dev/null; }
bare() { v=${1#*=}; v=${v#\"}; printf '%s' "${v%\"}"; }
end() { echo "$1" >&2; exit 255; }
empty= config=
while :; do
  case "$1" in
    --) shift; break ;;
    [!-]*) break ;;
    -n) empty=1 ;;
    -F) shift; config=$1 ;;
    -o) shift; case "$1" in
      UserKnownHostsFile=*) known=$(bare "$1") ;;
      GlobalKnownHostsFile=*) theirs=$(bare "$1") ;;
      IdentityFile=*) key=$(bare "$1") ;;
      StrictHostKeyChecking=*) strict=${1#*=} ;;
      PreferredAuthentications=*) ways=${1#*=} ;;
      Port=*) port=${1#*=} ;;
      ProxyCommand=*) by=${1#*=} ;;
    esac ;;
  esac
  shift
done
# git names where to without a `--`.
to=$1 last=$2 host=${1#*@}
[ "$port" = 22 ] && name=$host || name="[$host]:$port"
case "$(door mode)" in
  silent) end "ssh: connect to host $host port $port: Operation timed out" ;;
  refused) end "ssh: connect to host $host port $port: Connection refused" ;;
esac
# A gateway's command that fails is no connection, as with OpenSSH.
[ -z "$by" ] || /bin/sh -c "$(printf '%s' "$by" | sed 's/%%/%/g')" </dev/null || end 'Connection closed by UNKNOWN port 65535'
[ "$to" = tide-pool ] || {
  [ "$config" = /dev/null ] || end 'a config was read'
  has=$(cat "$known" "$theirs" 2>/dev/null | grep -F "$name ")
  # Of another port it takes the key it has of the host, when that is the one.
  [ -n "$has" ] || has=$(cat "$known" "$theirs" 2>/dev/null | grep -xF "$host $(door key)")
  if [ -z "$has" ]; then
    [ "$strict" = accept-new ] || end 'Host key verification failed.'
    echo "$name $(door key)" >> "$known"
  elif ! echo "$has" | grep -qF "$(door key)"; then
    end '@    WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!     @'
  fi
  in=
  case "$ways" in
    publickey) if [ -z "$key" ]; then [ -f "$HOME/door.theirs" ] && in=1; else
        pass=$("$SSH_ASKPASS" "$(printf "Enter passphrase for key '%.100s': " "$key")" </dev/null)
        pub=$(/usr/bin/ssh-keygen -y -P "$pass" -f "$key" | cut -d ' ' -f 1,2)
        [ -n "$pub" ] && grep -qE "^(restrict,pty )?$(printf '%s' "$pub" | sed 's/[+.]/\\&/g')" "@THERE@/.ssh/authorized_keys" && in=1
      fi ;;
    password)
      "$SSH_ASKPASS" "($to) Password for the reef: " >> "$HOME/door.leak"
      pass=$("$SSH_ASKPASS" "$to's password: ")
      echo asked >> "$HOME/door.asked"
      [ "$pass" = "$(door password)" ] && in=1 ;;
  esac
  [ -n "$in" ] || end "$to: Permission denied ($(door ways))."
}
[ -z "$empty" ] || exec </dev/null
case "$last" in *os-release*) [ -s "$HOME/door.system" ] || end 'Connection reset by peer'; door system; exit 0 ;; esac
cd "@CWD@" && /usr/bin/env -i@ENV@ /bin/sh -c "$last"
code=$?
[ "$(door mode)" = cut ] && [ -n "$empty" ] && end 'Connection reset by peer'
exit $code
"#;

pub struct Door {
    pub mac: Live,
    pub there: Live,
}

impl Door {
    pub fn new() -> Door {
        let (mac, there) = (Live::new(), systemd::linux());
        for own in [".mesa/default", "vault", "code"] {
            std::fs::remove_dir_all(there.home.join(own)).unwrap();
        }
        there.write("linger", "no\n");
        let bin = there.bin.display();
        there.tool(
            "sudo",
            &format!(
                "case \"$1\" in apt-get) ;; loginctl) echo yes > \"$HOME/linger\" ;; ln) ln -sf \"$3\" {bin}/mesa ;; *) exit 9 ;; esac\n"
            ),
        );
        let mesa = env!("CARGO_BIN_EXE_mesa");
        there.tool(
            "curl",
            &format!(
                r#"[ -f "$HOME/cut" ] && exit 22
cat <<'end'
mkdir -p "$HOME/.local/bin"
printf '#!/bin/sh\nexec {mesa} "$@"\n' > "$HOME/.local/bin/mesa"
chmod 755 "$HOME/.local/bin/mesa"
end
"#
            ),
        );
        mac.local_network();
        mac.tool("ssh-keygen", "exec /usr/bin/ssh-keygen \"$@\"\n");
        let env: String = there
            .env()
            .iter()
            .map(|(key, value)| format!(" {key}='{}'", value.to_string_lossy()))
            .collect();
        let ssh = SSH
            .replace("@THERE@", &there.home.to_string_lossy())
            .replace("@CWD@", &there.cwd.to_string_lossy())
            .replace("@ENV@", &env);
        mac.tool("ssh", &ssh);
        mac.write(".ssh/config", "Host tide-pool\n");
        mac.write(".ssh/known_hosts", &format!("reef.example {OTHER_KEY}\n"));
        let door = Door { mac, there };
        door.set("key", KEY);
        door.set("password", PASSWORD);
        door.set("ways", "publickey,password");
        door.system("ubuntu 24.04", 80_000_000);
        door
    }

    /// Sets `what` of the computer: its mode, its key, the ways in it says it has.
    pub fn set(&self, what: &str, value: &str) {
        self.mac.write(&format!("door.{what}"), value);
    }

    pub fn system(&self, system: &str, free: u64) {
        let df = format!("{system}\nFilesystem\n/dev/root 9 9 {free} 9% /\n");
        self.set("system", &df);
    }

    /// `machines connect` with `more`: its data.
    pub fn connect(&self, more: &[&str], stdin: &str) -> Value {
        let args = [&["machines", "connect", TO, "--json"], more].concat();
        let said = self.mac.said(&args, stdin, &[]);
        assert_eq!(said["ok"], true, "{said}");
        said["data"].clone()
    }

    /// `connect` with a yes to its key, and the password.
    pub fn sign_in(&self, password: &str) -> Value {
        let more = ["--trust", PRINT, "--password"];
        self.connect(&more, &format!("{password}\n"))
    }

    pub fn install(&self) -> Option<i32> {
        self.mac.run(&["machines", "install", "tide"], "", &[]).0
    }

    /// What lets a key in there.
    pub fn authorized(&self) -> String {
        let file = self.there.home.join(".ssh/authorized_keys");
        std::fs::read_to_string(file).unwrap_or_default()
    }

    /// The files Mesa keeps of machines on this Mac.
    pub fn keys(&self) -> Vec<String> {
        let kept = super::files(&self.mac.home.join(".mesa/.machine-keys"));
        kept.keys().map(|path| path.display().to_string()).collect()
    }
}
