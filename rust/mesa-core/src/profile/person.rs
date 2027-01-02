//! Whether a person started this call, by the processes above it. An agent can clear
//! MESA_SESSION_ID or pass --no-from; it cannot change which process started it.

use std::collections::HashMap;
use std::path::Path;

/// More processes than a real chain has, so a broken list ends the walk.
const MOST: usize = 64;

/// False whenever it cannot be told. What passes all the same: a process an agent left to launchd,
/// another tmux server it started, and another machine it signed in to.
pub(crate) fn started_this() -> bool {
    if super::context::agent_shell() {
        return false;
    }
    let ps = crate::shared::process::program("/bin/ps");
    // Whole lines, and nothing of the caller's: COLUMNS cuts them on Linux.
    let listed = std::process::Command::new(ps)
        .args(["-ww", "-axo", "pid=,ppid=,args="])
        .env_clear()
        .stdin(std::process::Stdio::null())
        .output();
    let Ok(ran) = listed else {
        return false;
    };
    let listed = String::from_utf8_lossy(&ran.stdout);
    let all = parse(&listed);
    // A forwarded call runs under `mesa serve`: its caller is at the other end of the socket, or on
    // the Mac that reached this machine, which says so itself (machines/link.rs).
    let peer = match crate::serve::served::peer() {
        Some(peer) => by_person(&all, peer),
        None => true,
    };
    peer && by_person(&all, std::process::id())
}

type Processes<'a> = HashMap<u32, (u32, &'a str)>;

fn parse(listed: &str) -> Processes<'_> {
    let row = |line: &'_ str| -> Option<(u32, (u32, usize))> {
        let mut words = line.split_ascii_whitespace();
        let (pid, parent) = (words.next()?.parse().ok()?, words.next()?);
        let end = parent.as_ptr() as usize - line.as_ptr() as usize + parent.len();
        Some((pid, (parent.parse().ok()?, end)))
    };
    listed
        .lines()
        .filter_map(|line| row(line).map(|(pid, (up, end))| (pid, (up, line[end..].trim()))))
        .collect()
}

fn by_person(all: &Processes, start: u32) -> bool {
    let Some((mut pid, _)) = all.get(&start).copied() else {
        return false;
    };
    // Mesa's servers run a call themselves. A shell between them is a check, a hook or an
    // automation's command.
    let mut between = false;
    for _ in 0..MOST {
        if pid <= 1 {
            return pid == 1;
        }
        let Some((parent, args)) = all.get(&pid) else {
            return false;
        };
        let words: Vec<&str> = args.split_ascii_whitespace().collect();
        let name = |word: &str| {
            let file = Path::new(word).file_name().unwrap_or_default();
            file.to_string_lossy().into_owned()
        };
        let names: Vec<String> = words.iter().take(2).map(|word| name(word)).collect();
        let agent = names
            .iter()
            .any(|n| ["claude", "codex", "agy"].contains(&n.as_str()))
            || words
                .first()
                .is_some_and(|w| w.contains("/claude/versions/"));
        let window =
            names.first().is_some_and(|n| n.starts_with("tmux")) && args.contains("-L mesa-");
        let mesa = names.first().is_some_and(|n| n == "mesa");
        if agent || window || (mesa && (between || !words.contains(&"serve"))) {
            return false;
        }
        between |= !mesa;
        pid = *parent;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(above: &str) -> bool {
        by_person(&parse(&format!("  9 8 mesa send a1b2c3d4 yes\n{above}")), 9)
    }

    #[test]
    fn a_person_is_told_from_an_agent_by_what_started_the_call() {
        for above in [
            " 8 1 /Applications/Mesa.app/Contents/MacOS/mesa phone serve",
            " 8 7 mesa --json serve\n 7 1 /Applications/Mesa.app/Contents/MacOS/mesa-app",
            " 8 7 -zsh\n 7 6 login -pf ana\n 6 1 /Applications/Terminal.app/Contents/MacOS/Terminal",
            " 8 7 -zsh\n 7 1 tmux -L own new-session",
        ] {
            assert!(person(above), "{above}");
        }
        for above in [
            " 8 7 /bin/zsh -c mesa\n 7 6 claude --settings={}\n 6 1 tmux -u -L mesa-default",
            " 8 7 /bin/zsh -c mesa\n 7 1 /Users/ana/.local/share/claude/versions/2.1.358 --bg",
            " 8 7 bash\n 7 1 node /opt/homebrew/bin/codex",
            " 8 7 -zsh\n 7 1 tmux -u -L mesa-default -f /dev/null start-server",
            // What an automation or a bot's check runs is no word of the person's now.
            " 8 7 sh -c mesa send\n 7 1 mesa automations tick",
            " 8 7 sh -c mesa send\n 7 1 mesa --json serve",
            " 8 1 mesa automations tick",
            // A chain that does not reach the top.
            " 8 7 -zsh",
            "",
        ] {
            assert!(!person(above), "{above}");
        }
    }
}
