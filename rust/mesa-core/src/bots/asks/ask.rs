//! What asks a bot by its name: a comment that starts with `@mesa <name>`, or the label `bot:<name>`.

use serde_json::Value;

use crate::shared::formats::schema::js_trim;
use crate::shared::text::untrusted::typeable;
use crate::tickets::remarks::{BOT_LABEL, bot_labels};

/// How much of an ask reaches a bot; it can read the rest where it was asked.
const ASK_CHARS: usize = 4_000;

/// What `text` asks of the bot `name`: the words after `@mesa <name>` at its start.
pub(crate) fn ask_of(text: &str, name: &str) -> Option<String> {
    let text = typeable(text);
    let text = js_trim(&text);
    let (mesa, rest) = text.split_once([' ', '\t'])?;
    let rest = rest.trim_start_matches([' ', '\t']);
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let (to, ask) = rest.split_at(end);
    let to = to.trim_end_matches([':', ',']);
    if !mesa.eq_ignore_ascii_case("@mesa") || !to.eq_ignore_ascii_case(name) {
        return None;
    }
    let ask = js_trim(ask);
    if ask.chars().count() <= ASK_CHARS {
        return Some(ask.to_owned());
    }
    let cut: String = ask.chars().take(ASK_CHARS).collect();
    Some(format!("{cut}... (cut)"))
}

/// Whether `label`, one of `bot_labels`, is that of the bot `name`.
pub(crate) fn is_label_of(label: &str, name: &str) -> bool {
    label[BOT_LABEL.len()..].eq_ignore_ascii_case(name)
}

/// Whether the ticket row `ticket` carries the label of the bot `name`.
pub(crate) fn labelled(ticket: &Value, name: &str) -> bool {
    bot_labels(ticket).iter().any(|l| is_label_of(l, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ask_starts_a_comment_and_names_the_bot() {
        let ask = |text: &str| ask_of(text, "scout");
        assert_eq!(
            ask("@mesa scout fix it\nand soon").as_deref(),
            Some("fix it\nand soon")
        );
        assert_eq!(ask(" @Mesa  Scout: fix it").as_deref(), Some("fix it"));
        assert_eq!(ask("@mesa scout").as_deref(), Some(""));
        for no in [
            "> @mesa scout fix",
            "hey @mesa scout",
            "@mesa scouts fix",
            "@mesa",
            "@mesa\nscout x",
            "",
        ] {
            assert_eq!(ask(no), None, "{no}");
        }
        assert!(ask(&format!("@mesa scout {}", "x".repeat(5000))).is_some_and(|a| a.len() < 4100));
    }
}
