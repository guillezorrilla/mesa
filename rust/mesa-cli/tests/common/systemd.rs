//! A person's own systemd for a Linux case: systemctl, loginctl and systemd-run, which keep what they are
//! told in the home, `units/<unit>` for each unit that runs and `enabled/<unit>` for each that starts by itself.

use super::Live;

const SYSTEMCTL: &str = r#"echo "$*" >> "$HOME/systemctl.log"
[ -n "$XDG_RUNTIME_DIR" ] && [ "$1" = --user ] || { echo 'Failed to connect to bus' >&2; exit 1; }
[ -f "$HOME/no-systemd" ] && { echo 'Failed to connect to bus: No medium found' >&2; exit 1; }
mkdir -p "$HOME/units" "$HOME/enabled"
verb=$2; shift 2
[ "$verb" = daemon-reload ] && exit 0
if [ "$verb" = show ]; then
  for unit; do :; done
  if [ -f "$HOME/units/$unit" ]; then printf 'ActiveState=active\nMainPID=4242\n'
  else printf 'ActiveState=inactive\nMainPID=0\n'; fi
  exit 0
fi
now=
[ "$1" = --now ] && { now=1; shift; }
[ -f "$HOME/.config/systemd/user/$1" ] || { echo "Unit $1 could not be found." >&2; exit 1; }
case "$verb$now" in
  enable) touch "$HOME/enabled/$1" ;;
  enable1) touch "$HOME/enabled/$1" "$HOME/units/$1" ;;
  disable) rm -f "$HOME/enabled/$1" ;;
  disable1) rm -f "$HOME/enabled/$1" "$HOME/units/$1" ;;
  start|restart) touch "$HOME/units/$1" ;;
  stop) rm -f "$HOME/units/$1" ;;
  *) echo "Unknown command verb $verb." >&2; exit 1 ;;
esac
"#;

const LOGINCTL: &str = r#"[ "$1 $3 $4 $5" = 'show-user -p Linger --value' ] || exit 1
cat "$HOME/linger"
"#;

const SYSTEMD_RUN: &str = r#"echo "$*" >> "$HOME/systemd-run.log"
while [ "$1" != -- ]; do shift; done
shift
exec "$@"
"#;

pub fn units(live: &Live, dir: &str) -> Vec<String> {
    let entries = std::fs::read_dir(live.home.join(dir)).into_iter().flatten();
    let mut names: Vec<String> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

pub const FILES: &str = ".config/systemd/user";

/// A Linux case whose person's systemd answers, with lingering on.
pub fn linux() -> Live {
    let live = Live::linux();
    answers(&live);
    live
}

pub fn answers(live: &Live) {
    live.tool("systemctl", SYSTEMCTL);
    live.tool("loginctl", LOGINCTL);
    live.tool("systemd-run", SYSTEMD_RUN);
    live.write("linger", "yes\n");
}
