//! What of a Receipt goes in a line. A Receipt holds what a person or an agent wrote (a title, a reason,
//! a goal in its command, labels an agent chose), so only what is named here is taken, and a text
//! only when it is one of Mesa's own words.

use serde_json::{Map, Value, json};

use crate::cli::table::{table, takes_string};

/// The numbers and switches Mesa itself puts in a Receipt's inputs and outputs.
const COUNTS: [&str; 12] = [
    "bytes",
    "chars",
    "diff",
    "files",
    "freedBytes",
    "notesWritten",
    "number",
    "older",
    "published",
    "replaced",
    "round",
    "turns",
];

/// `text` when it is a word of Mesa's own making: a code, a key or an id, with no space in it.
pub fn word(text: &str) -> Option<&str> {
    let fits = !text.is_empty()
        && text.len() <= 64
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b));
    fits.then_some(text)
}

/// A Receipt's own fields as a line's `data`.
pub fn receipt(fields: &Map<String, Value>) -> Map<String, Value> {
    let mut data = Map::new();
    let kind = fields
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or_default();
    for key in [
        "type", "status", "session", "actor", "agent", "org", "person",
    ] {
        if let Some(value) = fields.get(key).filter(|v| v.is_string()) {
            data.insert(key.into(), value.clone());
        }
    }
    let command = fields.get("command").and_then(Value::as_str);
    data.insert(
        "command".into(),
        json!(self::command(command.unwrap_or_default())),
    );
    // What an agent saved as its own decision is in its own words, the options too.
    let theirs = kind == "decision";
    let decisions = fields.get("decisions").and_then(Value::as_array);
    let decisions: Vec<Value> = decisions
        .into_iter()
        .flatten()
        .map(|d| decision(d, theirs))
        .collect();
    if !decisions.is_empty() {
        data.insert("decisions".into(), json!(decisions));
    }
    let empty = Value::Null;
    let inputs = fields.get("inputs").unwrap_or(&empty);
    let outputs = fields.get("outputs").unwrap_or(&empty);
    for from in [inputs, outputs] {
        for key in COUNTS {
            if let Some(value) = from.get(key).filter(|v| v.is_number() || v.is_boolean()) {
                data.insert(key.into(), value.clone());
            }
        }
    }
    for key in ["override", "via"] {
        if let Some(value) = outputs[key].as_str().and_then(word) {
            data.insert(key.into(), json!(value));
        }
    }
    if let Some(flags) = outputs["dangerousFlags"].as_str() {
        let flags: Vec<&str> = flags.split(' ').filter(|f| dangerous(f)).collect();
        data.insert("dangerousFlags".into(), json!(flags));
    }
    if outputs["sandboxOverride"].is_string() {
        data.insert("sandboxOverride".into(), json!(true));
    }
    if let Some(cost) = fields.get("cost").filter(|c| c.is_number()) {
        data.insert("costUsd".into(), cost.clone());
    }
    data
}

fn dangerous(flag: &str) -> bool {
    [
        "--dangerously-skip-permissions",
        "--dangerously-bypass-approvals-and-sandbox",
        "--sandbox=danger-full-access",
    ]
    .contains(&flag)
}

/// Why a Receipt was blocked or failed: the managed key, else the error's code.
pub fn reason(outputs: &Value) -> Option<String> {
    let code = outputs["key"]
        .as_str()
        .or(outputs["error"]["code"].as_str());
    code.and_then(word).map(str::to_owned)
}

/// A recorded decision with its numbers whole. An option that is not a word of Mesa's is
/// `option-1`, `option-2` in its place, the answer as the option it is.
fn decision(entry: &Value, theirs: bool) -> Value {
    let own = |text: &str| word(text).filter(|_| !theirs).map(str::to_owned);
    let options = entry["probabilities"].as_object();
    let named: Vec<(&String, String, &Value)> = options
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(at, (label, p))| (label, own(label).unwrap_or(format!("option-{}", at + 1)), p))
        .collect();
    let mut out = Map::new();
    let question = entry["question"].as_str().and_then(own);
    out.insert("question".into(), json!(question.unwrap_or("own".into())));
    for key in ["kind", "backend"] {
        if let Some(value) = entry[key].as_str().and_then(word) {
            out.insert(key.into(), json!(value));
        }
    }
    let answer = match &entry["answer"] {
        Value::String(text) => {
            let option = named.iter().find(|(label, _, _)| *label == text);
            json!(option.map(|(_, name, _)| name.clone()).or(own(text)))
        }
        other => other.clone(),
    };
    out.insert("answer".into(), answer);
    let probabilities = match options {
        Some(_) => named
            .iter()
            .map(|(_, name, p)| (name.clone(), (*p).clone()))
            .collect::<Map<_, _>>()
            .into(),
        None => entry["probabilities"].clone(),
    };
    out.insert("probabilities".into(), probabilities);
    out.insert("confidence".into(), entry["confidence"].clone());
    out.retain(|_, value| !value.is_null());
    Value::Object(out)
}

/// A Receipt's command as the name of the command and the flags it was given, each value as `***`:
/// an argument or a value may be a prompt, a title or a path.
pub fn command(text: &str) -> String {
    let words = words(text);
    let mut words = words
        .iter()
        .map(String::as_str)
        .skip_while(|w| *w == "mesa")
        .peekable();
    let globals = Some(&table().globals);
    while let Some(flag) = words.next_if(|w| w.starts_with("--")) {
        if !flag.contains('=') && takes_string(globals, &flag[2..]) == Some(true) {
            words.next();
        }
    }
    let rest: Vec<String> = words.map(str::to_owned).collect();
    let Some(command) = table().find(&rest) else {
        return "mesa ***".into();
    };
    let name = command["name"].as_str().unwrap_or_default();
    let mut out = format!("mesa {name}");
    let mut rest = rest.iter().skip(name.split(' ').count());
    while let Some(given) = rest.next() {
        let Some(flag) = given.strip_prefix("--") else {
            continue;
        };
        let (flag, joined) = flag
            .split_once('=')
            .map_or((flag, false), |(flag, _)| (flag, true));
        let takes = takes_string(command.get("flags"), flag).or(takes_string(globals, flag));
        match takes {
            Some(true) => {
                if !joined {
                    rest.next();
                }
                out.push_str(&format!(" --{flag} ***"));
            }
            Some(false) => out.push_str(&format!(" --{flag}")),
            None => {}
        }
    }
    out
}

/// The words of a command as receipts/write.rs `command` joins them: plain, or as a JSON string.
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let mut read = serde_json::Deserializer::from_str(rest).into_iter::<String>();
        let end = match rest.starts_with('"').then(|| read.next()) {
            Some(Some(Ok(word))) => {
                out.push(word);
                read.byte_offset()
            }
            _ => {
                let end = rest.find(' ').unwrap_or(rest.len());
                out.push(rest[..end].to_owned());
                end
            }
        };
        rest = rest[end..].trim_start();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_keeps_its_name_and_its_flags_alone() {
        for (given, kept) in [
            (
                "mesa vault save note --title \"The tide --json is out\" --json",
                "mesa vault save note --title *** --json",
            ),
            (
                "mesa --profile work open lantern-cove --goal=secret",
                "mesa open --goal ***",
            ),
            (
                "mesa open --agent codex \"say \\\"hi\\\" now\"",
                "mesa open --agent ***",
            ),
            ("mesa send 1a2b3c4d hello --lantern-is-out", "mesa send"),
            ("lantern out", "mesa ***"),
            ("", "mesa ***"),
        ] {
            assert_eq!(command(given), kept, "{given}");
        }
    }

    #[test]
    fn an_agents_own_options_are_numbered_and_their_odds_stay() {
        let entry = json!({"question": "Do we fire Ada", "kind": "Choice", "answer": "yes-fire",
            "probabilities": {"yes-fire": 0.7, "no, wait": 0.3}, "confidence": 0.7, "backend": "adapter"});
        let theirs = decision(&entry, true);
        assert_eq!(theirs["question"], "own");
        assert_eq!(theirs["answer"], "option-1");
        assert_eq!(
            theirs["probabilities"],
            json!({"option-1": 0.7, "option-2": 0.3})
        );
        let ours = decision(&entry, false);
        assert_eq!(
            ours["probabilities"],
            json!({"yes-fire": 0.7, "option-2": 0.3})
        );
    }
}
