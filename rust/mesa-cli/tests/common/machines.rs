//! A Mac and a machine it knows (ADR-0048), over a fake `ssh` that runs this same binary, or git, in
//! another invented home through a shell, as sshd would, or refuses, drops or hands back.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Stdio};

use serde_json::{Value, json};

use super::Live;

pub const SETUP: [&str; 4] = ["machines", "setup", "tide", "--json"];

/// This Mac and the machine `tide`, which the Mac knows.
pub struct Two {
    pub mac: Live,
    pub there: Live,
}

impl Two {
    pub fn new() -> Two {
        Two::with(Live::new())
    }

    pub fn with(there: Live) -> Two {
        Two::of(Live::new(), there)
    }

    /// `there` with Mesa and nothing of a profile yet.
    pub fn bare(mac: Live) -> Two {
        let there = Live::new();
        std::fs::remove_dir_all(there.home.join(".mesa/default")).unwrap();
        std::fs::remove_dir_all(there.home.join("vault")).unwrap();
        std::fs::remove_dir_all(there.home.join("code")).unwrap();
        Two::of(mac, there)
    }

    pub fn of(mac: Live, mut there: Live) -> Two {
        there.system = "linux";
        let two = Two { mac, there };
        let mesa = env!("CARGO_BIN_EXE_mesa");
        two.there.tool("mesa", &format!("exec {mesa} \"$@\"\n"));
        let env: String = two
            .there
            .env()
            .iter()
            .map(|(key, value)| format!(" {key}='{}'", value.to_string_lossy()))
            .collect();
        two.mac.tool(
            "ssh",
            &format!(
                r#"[ "$1" != -G ] || [ ! -f "$HOME/aliases" ] || {{ sed -n "s/^$3 /hostname /p" "$HOME/aliases" | tr A-Z a-z; exit 0; }}
printf '%s\n' "$*" >> "$HOME/ssh.log"
mode=$(cat "$HOME/ssh.mode" 2>/dev/null)
hello='{{"id":0,"code":0,"stdout":"{{\\"ok\\":true,\\"data\\":\\"0.0.1\\"}}","stderr":""}}'
for last; do :; done
there() {{ cd "{}" && /usr/bin/env -i{env} /bin/sh -c "$last"; }}
case "$mode" in
  refuse) echo 'ssh: connect to host tide-pool port 22: Connection refused' >&2; exit 255 ;;
  host) echo 'Host key verification failed.' >&2; exit 255 ;;
  no-mesa) echo 'bash: line 1: mesa: command not found' >&2; exit 127 ;;
  # Its output ends before it does, as with an ssh that is still on its way out.
  mute) echo 'zsh:1: command not found: mesa' >&2; exec >&-; sleep 1; exit 127 ;;
  old) read -r l; echo "$hello"; cat >/dev/null; exit 0 ;;
  # After so many requests, or replies, over all connections, the next one is lost with its connection.
  cut*|lost*) what=${{mode%%[0-9]*}}
    # Perl, as a shell reads a line of 4 MB in 4 million reads.
    count() {{ perl -e '$| = 1; my ($what, $shell, $mode) = @ARGV;
      while (my $line = <STDIN>) {{
        # Stop after exactly one file part, independent of the requests before it.
        if ($what eq "cutpart") {{
          print $line;
          if (index($line, q(\"do\":\"part\")) >= 0) {{ unlink $mode; last; }}
          next;
        }}
        my $n = 0;
        if (open my $f, "<", $mode) {{ $n = <$f>; close $f; $n =~ s/^$what//; }}
        if ($n <= 0) {{ unlink $mode; kill "TERM", $shell if $what ne "cut"; last; }}
        open my $f, ">", $mode; print $f $what . ($n - 1); close $f;
        print $line;
      }}' "$what" $$ "$HOME/ssh.mode"; }}
    case "$what $last" in
      *git*) ;;
      cut*) count | there; code=$?; [ -f "$HOME/ssh.mode" ] || exit 255; exit $code ;;
      # The machine goes on with what it was asked, so nothing here waits for its end.
      *) exec 3<&0; trap 'exit 255' TERM; pipe="$HOME/ssh.$$"; mkfifo "$pipe"
        # A shell of its own: Linux's keeps the old output open beside a redirected one.
        (exec <&3 >"$pipe" 2>/dev/null 3<&-; there) & count <"$pipe" & wait $!; exit 0 ;;
    esac ;;
  drop) read -r l; echo "$hello"; read -r l; echo "$l" >> "$HOME/sent.log"; exit 255 ;;
  back) rm "$HOME/ssh.mode"; read -r l; echo "$hello"; read -r l; echo '{{"id":1,"here":true,"code":0,"stdout":"","stderr":""}}'; cat >/dev/null; exit 0 ;;
esac
cd "{}" && exec /usr/bin/env -i{env} /bin/sh -c "$last"
"#,
                two.there.cwd.display(),
                two.there.cwd.display()
            ),
        );
        two.mac.json(
            &["machines", "add", "tide-pool", "--name", "tide", "--json"],
            &[],
        );
        two
    }

    pub fn mode(&self, mode: &str) {
        self.mac.write("ssh.mode", mode);
    }

    /// The fake `ssh` without a mode. It has none already when the last one was a cut that happened.
    pub fn answers(&self) {
        let _ = std::fs::remove_file(self.mac.home.join("ssh.mode"));
    }
}

/// The state of each step, by its id.
pub fn state(said: &Value, id: &str) -> String {
    let steps = said["data"]["steps"]
        .as_array()
        .unwrap_or_else(|| panic!("{said}"));
    let step = steps.iter().find(|s| s["id"] == id).unwrap();
    step["state"].as_str().unwrap().to_owned()
}

/// A sign-in on `tide` that this Mac follows, line by line.
pub struct SignIn {
    pub child: Child,
    pub lines: std::io::Lines<BufReader<std::process::ChildStdout>>,
}

impl SignIn {
    /// `mesa machines <args> --json`.
    pub fn start(two: &Two, args: &[&str]) -> SignIn {
        let mut child = two
            .mac
            .command(&[&["machines"], args, &["--json"]].concat())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        SignIn { child, lines }
    }

    pub fn next(&mut self) -> Value {
        serde_json::from_str(&self.lines.next().unwrap().unwrap()).unwrap()
    }

    pub fn code(&mut self, code: &str) {
        let mut stdin = self.child.stdin.as_ref().unwrap();
        writeln!(stdin, "{}", json!({"code": code})).unwrap();
    }
}

/// One left in the middle, as by a case that failed, waits for a person no longer.
impl Drop for SignIn {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
