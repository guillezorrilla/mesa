//! A Mac and a machine it knows (ADR-0048), over a fake `ssh` that runs this same binary, or git, in
//! another invented home through a shell, as sshd would, or refuses, drops or hands back.

use super::Live;

/// This Mac and the machine `tide`, which the Mac knows.
pub struct Two {
    pub mac: Live,
    pub there: Live,
}

impl Two {
    pub fn new() -> Two {
        Two::with(Live::new())
    }

    pub fn with(mut there: Live) -> Two {
        there.system = "linux";
        let two = Two {
            mac: Live::new(),
            there,
        };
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
                r#"printf '%s\n' "$*" >> "$HOME/ssh.log"
mode=$(cat "$HOME/ssh.mode" 2>/dev/null)
hello='{{"id":0,"code":0,"stdout":"{{\\"ok\\":true,\\"data\\":\\"0.0.1\\"}}","stderr":""}}'
for last; do :; done
case "$mode" in
  refuse) echo 'ssh: connect to host tide-pool port 22: Connection refused' >&2; exit 255 ;;
  host) echo 'Host key verification failed.' >&2; exit 255 ;;
  no-mesa) echo 'bash: line 1: mesa: command not found' >&2; exit 127 ;;
  old) read -r l; echo "$hello"; cat >/dev/null; exit 0 ;;
  drop) read -r l; echo "$hello"; read -r l; echo "$l" >> "$HOME/sent.log"; exit 255 ;;
  back) rm "$HOME/ssh.mode"; read -r l; echo "$hello"; read -r l; echo '{{"id":1,"here":true,"code":0,"stdout":"","stderr":""}}'; cat >/dev/null; exit 0 ;;
esac
cd "{}" && exec /usr/bin/env -i{env} /bin/sh -c "$last"
"#,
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
}
