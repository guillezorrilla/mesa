//! What a session may run unasked, as Claude Code's allow rules (agents/mesa-commands.ts): Mesa's own
//! commands, a bot's, those of one that only reads, and of a session started from a share.

use crate::agents::command::Launch;
use crate::agents::unasked::Unasked;
use crate::tickets::views::PROVIDERS;

/// The vault's and the Decision model's commands, which any run's agent runs unasked.
const MESA_COMMANDS: [&str; 7] = [
    "mesa vault context",
    "mesa vault search",
    "mesa vault read",
    "mesa vault goals",
    "mesa decisions evaluate",
    "mesa decisions advise",
    "mesa vault save",
];

/// What a session says to Mesa as its work, unasked too: what it reports to its parent, what it asks
/// its advisor, what a bot keeps of its own, and the task it was given. None starts anything or acts outside Mesa.
const WORK_COMMANDS: [&str; 8] = [
    "mesa report",
    "mesa advisor ask",
    "mesa advisor plan",
    "mesa bots remember",
    "mesa bots items",
    "mesa bots checked",
    "mesa bots waits",
    "mesa tasks show",
];

/// `MESA_SESSION_COMMANDS`: the Mesa commands a session's agent runs unasked.
pub(crate) fn session_commands() -> impl Iterator<Item = &'static str> {
    MESA_COMMANDS.into_iter().chain(WORK_COMMANDS)
}

/// What a bot's Home and its workers run unasked besides, so a bot that asks first does not ask before
/// its own work: Mesa's coordination and reads, each with its own guards, and shell commands that
/// only read. Nothing here writes outside Mesa.
const BOT_COMMANDS: [&str; 28] = [
    "mesa worker",
    "mesa reports",
    "mesa show",
    "mesa tasks",
    "mesa advisor",
    "mesa bots show",
    "mesa bots goals",
    "mesa bots overview",
    "mesa bots pass",
    "mesa bots proposals",
    "mesa bots propose",
    "mesa bots reading",
    "mesa prs show",
    "mesa prs diff",
    "mesa prs file",
    "mesa prs checks",
    "mesa prs log",
    "mesa git status",
    "mesa git diff",
    "mesa git graph",
    "mesa git compare",
    "mesa git branches",
    "mesa git blame",
    "mesa git log",
    "mesa search",
    "mesa help",
    "pwd",
    "git status",
];

/// Reads a bot's sessions run unasked as written only: their subcommands write.
const BOT_READS: [&str; 11] = [
    "mesa projects",
    "mesa projects --json",
    "mesa sessions",
    "mesa sessions --json",
    "mesa sessions --bots --json",
    "mesa sessions --all --json",
    "mesa prs --json",
    "mesa prs --mine --json",
    "mesa tickets --mine --json",
    "mesa usage",
    "mesa usage --json",
];

/// What a bot that only reads runs too, as nobody is asked: its answer to an ask, which goes to that
/// thread alone, and one ticket read from its tracker.
const READ_COMMANDS: [&str; 2] = ["mesa slack reply", "mesa tickets show"];

/// The list of all tickets, which only a bot that only reads runs unasked, as written: other flags reach further, and its
/// subcommands write.
const LISTS_TICKETS: &str = "mesa tickets --json";
/// How its next page starts; `next_page` holds what follows.
const NEXT_TICKETS: &str = "mesa tickets --json --tracker";

/// Claude Code leaves these tools out unless a rule names them. Named for a folder they are there and
/// allow no more than its own folders do; a bare `Grep` would search the whole disk unasked.
const SEARCH_TOOLS: [&str; 2] = ["Grep(./**)", "Glob(./**)"];

/// `CLAUDE_MESA_ALLOW`: one argv word, `--allowedTools=Bash(<command>:*),...`.
pub fn claude_mesa_allow() -> String {
    format!("--allowedTools={}", allow(session_commands()).join(","))
}

/// Where a session started from a share reads it (sessions/share/opening/start.rs), as Claude Code's rule.
const SHARED_FILES: &str = "Read(~/.mesa/*/shared/**)";

fn shared(launch: &Launch) -> bool {
    launch.defaults["mode"] == crate::agents::permission_modes::SHARED
}

fn of_bot(launch: &Launch) -> bool {
    !shared(launch) && !launch.defaults["mode"].is_null()
}

/// The commands a session started with `launch` runs unasked: a bot's (its mode is in its defaults,
/// agents/permission_modes.rs) also runs `BOT_COMMANDS` and `BOT_READS`. One started from a share asks before it
/// writes to the vault, which other sessions trust.
pub(super) fn unasked(launch: &Launch) -> Unasked {
    let (commands, exact) = if shared(launch) {
        let kept = session_commands().filter(|c| *c != "mesa vault save");
        (kept.collect(), Vec::new())
    } else if only_reads(launch) {
        let exact = BOT_READS.into_iter().chain([LISTS_TICKETS]);
        (read_commands().collect(), exact.collect())
    } else if of_bot(launch) {
        let commands = session_commands().chain(BOT_COMMANDS);
        (commands.collect(), BOT_READS.to_vec())
    } else {
        (session_commands().collect(), Vec::new())
    };
    Unasked { commands, exact }
}

/// `claude_mesa_allow` for a session started with `launch`. One started from a share reads the
/// share unasked.
pub fn claude_allow(launch: &Launch) -> String {
    let unasked = unasked(launch);
    let mut rules = allow(unasked.commands.into_iter());
    rules.extend(unasked.exact.iter().map(|c| format!("Bash({c})")));
    if shared(launch) {
        rules.push(SHARED_FILES.to_owned());
    } else if of_bot(launch) {
        rules.extend(SEARCH_TOOLS.map(str::to_owned));
    }
    if only_reads(launch) {
        // A rule cannot say what a cursor is: the session's hook asks `mesa_reads` too, and refuses the rest.
        rules.push(format!("Bash({NEXT_TICKETS}:*)"));
    }
    format!("--allowedTools={}", rules.join(","))
}

pub(crate) fn only_reads(launch: &Launch) -> bool {
    launch.defaults["mode"] == crate::agents::permission_modes::READ
}

/// The Mesa commands of a bot that only reads: not one that starts a session, whose project's setup
/// runs, nor one that writes to the vault, which other sessions trust.
fn read_commands() -> impl Iterator<Item = &'static str> {
    let all = session_commands().chain(BOT_COMMANDS).chain(READ_COMMANDS);
    all.filter(|c| !["mesa worker", "mesa vault save"].contains(c))
}

/// Whether a bot that only reads may run the Mesa command `words`.
pub(crate) fn mesa_reads(words: &str) -> bool {
    let is = |c: &str| {
        words
            .strip_prefix(c)
            .is_some_and(|w| w.is_empty() || w.starts_with(' '))
    };
    BOT_READS.contains(&words)
        || words == LISTS_TICKETS
        || next_page(words)
        || read_commands().any(is)
}

/// Whether `words` asks one tracker for the page after a cursor, and for nothing else. Its cursor is the JSON a
/// page gave, in single quotes as the shell takes it or bare as the command does.
fn next_page(words: &str) -> bool {
    let after = words
        .strip_prefix(NEXT_TICKETS)
        .and_then(|rest| rest.strip_prefix(' '))
        .and_then(|rest| rest.split_once(" --after "));
    after.is_some_and(|(tracker, cursor)| {
        let quoted = cursor.strip_prefix('\'').and_then(|c| c.strip_suffix('\''));
        let cursor = quoted.unwrap_or(cursor);
        PROVIDERS.iter().any(|(id, _)| *id == tracker)
            && !cursor.contains('\'')
            && serde_json::from_str::<std::collections::BTreeMap<String, String>>(cursor).is_ok()
    })
}

/// `CLAUDE_MESA_TOOLS`: Claude Code's allow rule for each Mesa command of a headless run.
pub fn mesa_rules() -> Vec<String> {
    allow(MESA_COMMANDS.into_iter())
}

fn allow(commands: impl Iterator<Item = &'static str>) -> Vec<String> {
    commands.map(|c| format!("Bash({c}:*)")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;
    #[test]
    fn a_session_reports_and_asks_its_advisor_unasked_and_a_headless_run_does_not() {
        let session = claude_mesa_allow();
        assert!(
            session.contains("Bash(mesa report:*)")
                && session.contains("Bash(mesa advisor plan:*)")
        );
        assert!(!mesa_rules().contains(&"Bash(mesa report:*)".to_owned()));
        // What acts outside Mesa or starts an agent still asks.
        for asks in [
            "mesa worker",
            "mesa merge",
            "mesa send",
            "mesa advisor answer",
        ] {
            assert!(!session_commands().any(|c| asks.starts_with(c)), "{asks}");
        }
    }

    #[test]
    fn a_bots_sessions_run_their_coordination_and_reads_unasked_and_no_other_session_does() {
        let profile = json!({"claude": {}, "codex": {}, "antigravity": {}});
        let launch = |defaults| Launch {
            defaults,
            model: None,
            effort: None,
            reads: None,
        };
        let bot = crate::agents::permission_modes::session_defaults(&profile, Some("ask"));
        let flag = claude_allow(&launch(&bot));
        for runs in [
            "mesa worker",
            "mesa reports",
            "mesa bots items",
            "mesa show",
            "mesa tasks",
        ] {
            assert!(flag.contains(&format!("Bash({runs}:*)")), "{runs}");
        }
        for runs in ["pwd", "git status"] {
            assert!(flag.contains(&format!("Bash({runs}:*)")), "{runs}");
        }
        for asks in [
            "git push",
            "git commit",
            "rm",
            "mesa merge",
            "mesa bots set",
            "gh",
        ] {
            assert!(!flag.contains(&format!("Bash({asks}:*)")), "{asks}");
        }
        // Their subcommands write, so only the listing itself is allowed.
        for exact in ["mesa projects", "mesa sessions", "mesa usage"] {
            assert!(flag.contains(&format!("Bash({exact} --json)")), "{exact}");
            assert!(!flag.contains(&format!("Bash({exact}:*)")), "{exact}");
        }
        assert!(flag.contains(",Grep(./**),Glob(./**)"), "{flag}");
        assert!(!flag.contains("mesa slack reply"), "{flag}");
        let read = crate::agents::permission_modes::session_defaults(&profile, Some("read"));
        let read = launch(&read);
        assert!(claude_allow(&read).contains("Bash(mesa slack reply:*)"));
        assert!(!claude_allow(&read).contains("mesa vault save"));
        assert!(!claude_allow(&read).contains("mesa worker"));
        assert!(mesa_reads("mesa usage --json") && mesa_reads("mesa slack reply a1 hi"));
        let page = r#"mesa tickets --json --tracker github --after '{"github":"2"}'"#;
        for yes in [LISTS_TICKETS, page] {
            assert!(mesa_reads(yes), "{yes}");
        }
        assert!(claude_allow(&read).contains("Bash(mesa tickets --json),"));
        assert!(!claude_allow(&launch(&bot)).contains("mesa tickets --json"));
        for no in [
            "mesa tickets",
            "mesa tickets --json follow cove all",
            "mesa tickets --json --view all",
            "mesa tickets --json --tracker github",
            "mesa tickets --json --tracker github --after x",
            "mesa tickets --json --tracker tides --after '{}'",
            r#"mesa tickets --json --tracker github --after '{"a":"b"}' --scope c"#,
            r#"mesa tickets --json --tracker github --after '{"a":"b' --scope 'c"}'"#,
            "mesa tickets --json --tracker github move github:cove#1 --after '{}'",
            "mesa tickets comment github:cove#1 hi",
            "mesa tickets create cove hi",
            "mesa usage reset",
            "mesa worker cove x",
            "mesa showing",
            "mesa vault save note",
        ] {
            assert!(!mesa_reads(no), "{no}");
        }
        assert_eq!(claude_allow(&launch(&profile)), claude_mesa_allow());
        let shared = crate::agents::permission_modes::session_defaults(&profile, Some("shared"));
        let flag = claude_allow(&launch(&shared));
        assert!(flag.contains("Bash(mesa report:*)") && flag.contains(SHARED_FILES));
        for asks in ["mesa vault save", "mesa worker", "mesa send", "mesa open"] {
            assert!(!flag.contains(asks), "{asks}");
        }
    }
}
