//! An agent's pane read as a state and a last output line: core's agents/claude/screen.ts,
//! agents/codex/screen.ts and agents/antigravity/screen.ts.

use crate::shared::formats::schema::{is_js_space, js_trim};

/// A JavaScript line terminator, which `.` and `^`/`$` (with `m`) stop at.
fn terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// The state a screen tail shows, for `agent`.
pub fn state(agent: &str, tail: &str) -> Option<&'static str> {
    if super::first_page::shows(agent, tail) {
        return Some("waiting-question");
    }
    match agent {
        "claude" => claude_state(tail),
        "codex" => codex_state(tail),
        "antigravity" => {
            let lower = tail.to_lowercase();
            if lower.contains("requesting permission for:") {
                Some("waiting-permission")
            // Its footer while a turn runs, 1.2's and 1.6's.
            } else if lower.contains("generating..") || lower.contains("esc to cancel") {
                Some("working")
            } else if lower.contains("? for shortcuts") {
                Some("idle")
            } else {
                None
            }
        }
        _ => None,
    }
}

/// The board's last output line, for `agent`.
pub fn last_line(agent: &str, tail: &str) -> Option<String> {
    let line = match agent {
        "claude" => recent_above_prompt(tail)
            .split('\n')
            .map(js_trim)
            .rfind(|l| !l.is_empty() && !is_dead_line(l))
            .map(str::to_owned),
        "codex" => {
            let lines: Vec<&str> = tail.split('\n').map(js_trim).collect();
            let composer = lines.iter().enumerate().fold(lines.len(), |at, (i, l)| {
                if l.starts_with("\u{203a} ") { i } else { at }
            });
            lines[..composer]
                .iter()
                .rfind(|l| l.starts_with("\u{2022} ") && !l.to_lowercase().starts_with(STATUS))
                .map(|l| (*l).to_owned())
        }
        "antigravity" => tail
            .split('\n')
            .map(js_trim)
            .rfind(|p| {
                !p.is_empty()
                    && *p != ">"
                    && !p.starts_with("\u{2500}\u{2500}")
                    && !p.starts_with("? for shortcuts")
            })
            .map(str::to_owned),
        _ => None,
    }?;
    // ponytail: 200 code points, as the board shows one line.
    Some(line.chars().take(200).collect())
}

/// tmux's own line under a dead pane: `/^Pane is dead \(/`.
fn is_dead_line(l: &str) -> bool {
    l.starts_with("Pane is dead (")
}

/// RULE: `/^[-─\s]*$/` (one line, as `.test` reads a line here).
fn rule(l: &str) -> bool {
    l.chars()
        .all(|c| c == '-' || c == '\u{2500}' || is_js_space(c))
}

/// `recentAbovePrompt` (CCManager's getRecentContentAbovePromptBox).
fn recent_above_prompt(tail: &str) -> String {
    let lines: Vec<&str> = tail.split('\n').collect();
    let borders: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            let t = js_trim(l);
            !t.is_empty() && t.chars().all(|c| c == '\u{2500}')
        })
        .map(|(i, _)| i)
        .collect();
    let end = if borders.len() >= 2 {
        borders[borders.len() - 2]
    } else {
        lines.len()
    };
    let mut above: Vec<&str> = lines[..end].to_vec();
    while above
        .last()
        .is_some_and(|l| rule_line(l) || js_trim(l) == "\u{276f}")
    {
        above.pop();
    }
    let mut start = above.len();
    while start > 0 && !rule_line(above[start - 1]) {
        start -= 1;
    }
    above[start..].join("\n")
}

/// RULE tested on one split line, which may hold a \r: `$` without `m` is the string's end.
fn rule_line(l: &str) -> bool {
    rule(l)
}

const SPINNER_CHARS: &str = "\u{2731}\u{2732}\u{2733}\u{2734}\u{2735}\u{2736}\u{2737}\u{2738}\u{2739}\u{273a}\u{273b}\u{273c}\u{273d}\u{273e}\u{273f}\u{2740}\u{2741}\u{2742}\u{2743}\u{2747}\u{2748}\u{2749}\u{274a}\u{274b}\u{2722}\u{2723}\u{2724}\u{2725}\u{2726}\u{2727}\u{2728}\u{229b}\u{2295}\u{2299}\u{25c9}\u{25ce}\u{25cd}\u{2042}\u{2055}\u{203b}\u{235f}\u{263c}\u{2605}\u{2606}\u{b7}\u{2022}\u{23fa}\u{25b8}\u{25b9}\u{2219}\u{22c5}\u{25cb}\u{25cf}";

/// SPINNER_ACTIVITY: `/^[spinner] \S+ing.*…/m`.
fn spinner_activity(text: &str) -> bool {
    text.split(terminator).any(|line| {
        let mut chars = line.chars();
        let (Some(c), Some(' ')) = (chars.next(), chars.next()) else {
            return false;
        };
        if !SPINNER_CHARS.contains(c) {
            return false;
        }
        let rest: &str = chars.as_str();
        // The first run of non-space characters must hold `ing` after its first character,
        // and an ellipsis must follow that `ing` on the line.
        let run_end = rest.find(is_js_space).unwrap_or(rest.len());
        let run = &rest[..run_end];
        let first = run.chars().next().map_or(0, char::len_utf8);
        run.char_indices()
            .filter(|(i, _)| *i >= first)
            .any(|(i, _)| run[i..].starts_with("ing") && rest[i + 3..].contains('\u{2026}'))
    })
}

/// TOKEN_STATS: `/\([^)]*\d[^)]*tokens\s*\)/i`.
fn token_stats(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.match_indices('(').any(|(open, _)| {
        let inner = &lower[open + 1..];
        let Some(close) = inner.find(')') else {
            return false;
        };
        let inside = inner[..close].trim_end_matches(is_js_space);
        let Some(head) = inside.strip_suffix("tokens") else {
            return false;
        };
        head.bytes().any(|b| b.is_ascii_digit())
    })
}

/// `/(?:do you want|would you like).+\n+[\s\S]*?\d+\.\s*yes/` on the lowered tail.
fn permission_menu(lower: &str) -> bool {
    ["do you want", "would you like"].iter().any(|phrase| {
        lower.match_indices(phrase).any(|(at, _)| {
            let after = &lower[at + phrase.len()..];
            let run = after.find(terminator).unwrap_or(after.len());
            if run == 0 || !after[run..].starts_with('\n') {
                return false;
            }
            numbered(&after[run..], "yes")
        })
    })
}

/// `/\d+\.\s*<word>/`: a digit, a dot, spaces, then the word.
fn numbered(text: &str, word: &str) -> bool {
    text.match_indices('.').any(|(dot, _)| {
        dot > 0
            && text.as_bytes()[dot - 1].is_ascii_digit()
            && text[dot + 1..]
                .trim_start_matches(is_js_space)
                .starts_with(word)
    })
}

fn claude_state(tail: &str) -> Option<&'static str> {
    if js_trim(tail).is_empty() {
        return None;
    }
    let lower = tail.to_lowercase();
    if lower.contains("\u{2315} search\u{2026}") {
        return Some("idle");
    }
    if lower.contains("ctrl+r to toggle") {
        return None;
    }
    if lower.contains("enter to select") {
        return Some("waiting-question");
    }
    if permission_menu(&lower) {
        return Some("waiting-permission");
    }
    let deny = lower.match_indices('.').any(|(dot, _)| {
        dot > 0 && lower.as_bytes()[dot - 1].is_ascii_digit() && {
            let rest = lower[dot + 1..].trim_start_matches(is_js_space);
            rest.strip_prefix("deny")
                .is_some_and(|r| r.trim_start_matches(is_js_space).starts_with("(esc)"))
        }
    });
    if lower.contains("esc to cancel") || deny {
        return Some("waiting-permission");
    }
    let recent = recent_above_prompt(tail);
    let busy = recent.to_lowercase();
    if busy.contains("esc to interrupt") || busy.contains("ctrl+c to interrupt") {
        return Some("working");
    }
    if spinner_activity(&recent) || token_stats(&recent) {
        return Some("working");
    }
    Some("idle")
}

const STATUS: &str = "\u{2022} working (";

fn codex_state(tail: &str) -> Option<&'static str> {
    let lower = tail.to_lowercase();
    let shows = |texts: &[&str]| texts.iter().any(|t| lower.contains(t));
    if shows(&[
        "hooks need review",
        "choose working directory to resume this session",
    ]) {
        return Some("waiting-question");
    }
    // A dialog takes the composer's place, so its keys end the pane; above a composer they are text
    // the agent wrote. A narrow pane wraps the line.
    let last: Vec<&str> = lower
        .lines()
        .map(js_trim)
        .filter(|l| !l.is_empty())
        .collect();
    let end = last[last.len().saturating_sub(2)..].join(" ");
    if end.contains("press enter to confirm or esc to cancel") {
        return Some("waiting-permission");
    }
    if shows(&[STATUS, "esc to interrupt"]) {
        return Some("working");
    }
    if lower.contains("\u{203a} ask codex to do anything") {
        return Some("idle");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_page_waits_for_the_person() {
        for (agent, page) in [
            (
                "claude",
                "Choose the text style that looks best\nTo change this later, run /theme",
            ),
            ("codex", "Do you trust the contents of this directory?"),
            (
                "antigravity",
                "Choose your color scheme\n> 1. Terminal\n? for shortcuts",
            ),
            ("antigravity", "Terms of Service & Data Use\n> Continue"),
        ] {
            assert_eq!(state(agent, page), Some("waiting-question"), "{page}");
        }
    }

    #[test]
    fn reads_claude_screens() {
        assert_eq!(
            state(
                "claude",
                "\u{273b} Thinking\u{2026} (12s \u{b7} 300 tokens)"
            ),
            Some("working")
        );
        assert_eq!(
            state("claude", "Do you want to edit x?\n 1. Yes\n 2. No"),
            Some("waiting-permission")
        );
        assert_eq!(state("claude", "done\n\u{276f} "), Some("idle"));
        assert_eq!(state("claude", "  \n"), None);
        let agy = |shown: &str| state("antigravity", shown);
        let asks = "Requesting permission for:\n   touch x\nRun this command?\n> 1. Yes\nesc to cancel   Gemini Helium";
        assert_eq!(agy(asks), Some("waiting-permission"));
        assert_eq!(
            agy("Thinking\nesc to cancel   Gemini Helium"),
            Some("working")
        );
        assert_eq!(agy("done\n? for shortcuts   Gemini Helium"), Some("idle"));
        assert_eq!(
            state("codex", "\u{203a} Ask Codex to do anything"),
            Some("idle")
        );
        assert_eq!(
            last_line("claude", "hello\nworld\n").as_deref(),
            Some("world")
        );
    }
}
