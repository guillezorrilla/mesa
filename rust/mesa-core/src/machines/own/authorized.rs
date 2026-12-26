//! The line of Mesa's key in a machine's own `authorized_keys`: put in once, and taken out when the machine is
//! removed. Both are fixed scripts, and the line is made of nothing a person typed.

use crate::shared::process::shell_word;

const ADD: &str = r#"umask 077; cd && mkdir -p .ssh && f=.ssh/authorized_keys && touch "$f" && { grep -qxF -e "$1" "$f" || { [ -z "$(tail -c 1 "$f")" ] || echo >> "$f"; printf "%s\n" "$1" >> "$f"; }; }"#;

const TAKE_OUT: &str = r#"umask 077; cd && f=.ssh/authorized_keys && { grep -vxF -e "$1" "$f" > "$f.mesa"; [ $? -le 1 ]; } && cat "$f.mesa" > "$f"; done=$?; rm -f "$f.mesa"; exit $done"#;

fn script(text: &str, line: &str) -> String {
    format!("sh -c {} mesa {}", shell_word(text), shell_word(line))
}

pub fn add(line: &str) -> String {
    script(ADD, line)
}

pub fn take_out(line: &str) -> String {
    script(TAKE_OUT, line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_is_there_once_and_the_others_stay() {
        let home = std::env::temp_dir().join(format!("mesa-authorized-{}", std::process::id()));
        std::fs::create_dir_all(home.join(".ssh")).unwrap();
        let file = home.join(".ssh/authorized_keys");
        // The last line of a file written by hand may have no end.
        std::fs::write(&file, "ssh-ed25519 AAAA theirs").unwrap();
        let sh = |line: &str| {
            let mut sh = std::process::Command::new("/bin/sh");
            assert!(
                sh.args(["-c", line])
                    .env("HOME", &home)
                    .status()
                    .unwrap()
                    .success()
            );
            std::fs::read_to_string(&file).unwrap()
        };
        let line = "restrict,pty ssh-ed25519 BBBB mesa";
        let both = format!("ssh-ed25519 AAAA theirs\n{line}\n");
        assert_eq!(sh(&add(line)), both);
        assert_eq!(sh(&add(line)), both);
        assert_eq!(sh(&take_out(line)), "ssh-ed25519 AAAA theirs\n");
        std::fs::remove_dir_all(&home).unwrap();
    }
}
