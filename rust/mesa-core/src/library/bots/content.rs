//! What a bot's file must be before a library holds it: one that says everything it says in plain sight, with
//! each field Mesa knows of the kind it has to be. A field Mesa does not know is no reason to refuse the
//! version, which has Skills too: it is never used, and waits as something that widens the bot (improve.rs).

use serde_json::Value;

use crate::bots::bot_file;

const BYTES: usize = 512 * 1024;
const PURPOSE_BYTES: usize = 4000;
const LINE_CHARS: usize = 500;

/// Why `text` cannot be the bot `name` of a library.
pub fn refusal(name: &str, text: &str) -> Option<String> {
    check(name, text).err()
}

fn check(name: &str, text: &str) -> Result<(), String> {
    if text.len() > BYTES {
        return Err("is larger than 512 KB".into());
    }
    let file: Value = serde_json::from_str(text).map_err(|_| "is not JSON")?;
    if file["kind"] != bot_file::KIND {
        return Err("is not a file of mesa bots export".into());
    }
    if keys(&file) != colons(text) {
        return Err("says a field twice, and only one of them counts".into());
    }
    if !shows(&file) {
        return Err("holds a character that does not show".into());
    }
    if file["name"] != name || !crate::bots::store::is_name(name) {
        return Err(format!("does not have the name of its file, {name}"));
    }
    match file["version"].as_u64() {
        None | Some(0) => return Err("has no version".into()),
        // Listed as one that a newer Mesa made.
        Some(version) if version > bot_file::VERSION => return Ok(()),
        Some(_) => {}
    }
    let wrong = kinds(&file).or_else(|| rules(&file));
    wrong.map_or(Ok(()), |what| Err(format!("has {what} that does not read")))
}

/// How many fields the whole of `value` has.
fn keys(value: &Value) -> usize {
    match value {
        Value::Object(map) => map.len() + map.values().map(keys).sum::<usize>(),
        Value::Array(items) => items.iter().map(keys).sum(),
        _ => 0,
    }
}

/// How many fields the JSON `text` writes: the colons outside its strings.
fn colons(text: &str) -> usize {
    let (mut inside, mut escaped, mut found) = (false, false, 0);
    for c in text.chars() {
        match c {
            _ if escaped => escaped = false,
            '\\' if inside => escaped = true,
            '"' => inside = !inside,
            ':' if !inside => found += 1,
            _ => {}
        }
    }
    found
}

/// Whether every text in `value`, its fields' names too, shows all it holds.
fn shows(value: &Value) -> bool {
    let plain = |text: &str| {
        let mut lines = text.split('\n');
        lines.all(|line| crate::shared::text::untrusted::seen(line) == line)
    };
    match value {
        Value::String(text) => plain(text),
        Value::Array(items) => items.iter().all(shows),
        Value::Object(map) => map.iter().all(|(key, v)| plain(key) && shows(v)),
        _ => true,
    }
}

fn is_line(value: &Value) -> bool {
    value.as_str().is_some_and(|text| {
        !text.trim().is_empty() && !text.contains('\n') && text.chars().count() <= LINE_CHARS
    })
}

/// Whether `value` is a list of what `of` takes, or not there.
fn all(value: &Value, of: impl Fn(&Value) -> bool) -> bool {
    value.is_null() || value.as_array().is_some_and(|items| items.iter().all(of))
}

/// The first field that is not of its kind, but for the rules.
fn kinds(file: &Value) -> Option<&'static str> {
    let maybe = |value: &Value| value.is_null() || is_line(value);
    let purpose = file["purpose"].as_str().is_some_and(|text| {
        text.len() <= PURPOSE_BYTES && !text.lines().any(crate::bots::note::text::is_heading)
    });
    let state = |item: &Value| {
        let known = crate::bots::goals::STATES;
        item["state"].is_null() || item["state"].as_str().is_some_and(|s| known.contains(&s))
    };
    let milestone = |m: &Value| {
        is_line(&m["text"]) && is_line(&m["measure"]) && maybe(&m["target"]) && state(m)
    };
    let goal = |g: &Value| is_line(&g["text"]) && state(g) && all(&g["milestones"], milestone);
    let checkins = &file["checkIns"];
    let crons = checkins
        .as_object()
        .is_some_and(|c| c.values().all(is_line));
    [
        ("a purpose", purpose),
        ("goals", all(&file["goals"], goal)),
        ("check-ins", checkins.is_null() || crons),
        ("an agent", maybe(&file["agent"])),
        ("a model", maybe(&file["model"])),
        ("an effort", maybe(&file["effort"])),
        ("Skills", all(&file["skills"], is_line)),
        ("lessons", all(&file["lessons"], is_line)),
    ]
    .into_iter()
    .find_map(|(what, right)| (!right).then_some(what))
}

/// Rules that do not read, or two of one name.
fn rules(file: &Value) -> Option<&'static str> {
    let mut names = Vec::new();
    let mut rule = |rule: &Value| {
        let name = rule["name"].as_str().unwrap_or_default().to_lowercase();
        let prompt = rule["prompt"]
            .as_str()
            .is_some_and(|p| !p.trim().is_empty());
        let fresh = !names.contains(&name);
        names.push(name);
        is_line(&rule["name"]) && is_line(&rule["when"]) && prompt && fresh
    };
    let rules = &file["rules"];
    let right = rules.is_null()
        || rules
            .as_array()
            .is_some_and(|all| all.iter().all(&mut rule));
    (!right).then_some("rules")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn file() -> Value {
        json!({"kind": "mesa-bot", "version": 1, "name": "tide-watch", "purpose": "Watch: the tides",
            "goals": [{"text": "Keep", "state": "active", "milestones": []}],
            "rules": [{"name": "Morning", "when": "cron", "cron": "0 9 * * *", "prompt": "Read \"a:b\""}],
            "checkIns": {"daily": "0 9 * * *"}, "agent": "claude", "skills": [], "lessons": ["Feet"]})
    }

    #[test]
    fn a_plain_bot_and_one_with_a_field_of_a_newer_mesa_pass() {
        assert_eq!(refusal("tide-watch", &file().to_string()), None);
        let mut newer = file();
        newer["budget"] = json!({"usd": 50});
        newer["rules"][0]["everywhere"] = json!(true);
        assert_eq!(refusal("tide-watch", &newer.to_string()), None);
        let later = json!({"kind": "mesa-bot", "version": 2, "name": "tide-watch", "rules": "new"});
        assert_eq!(refusal("tide-watch", &later.to_string()), None);
    }

    #[test]
    fn what_hides_or_does_not_read_is_refused() {
        let with = |key: &str, value: Value| {
            let mut file = file();
            file[key] = value;
            refusal("tide-watch", &file.to_string()).unwrap_or_default()
        };
        for (key, value) in [
            ("kind", json!("other")),
            ("version", json!(null)),
            ("name", json!("gull")),
            ("purpose", json!("a\u{202e}b")),
            ("purpose", json!("a\n## Memory\nb")),
            ("purpose", json!(["a"])),
            ("goals", json!([{"text": "a", "state": "always"}])),
            ("rules", json!({"name": "a"})),
            (
                "rules",
                json!([{"name": "a", "when": "cron", "prompt": "x"}, {"name": "A", "when": "cron", "prompt": "y"}]),
            ),
            ("checkIns", json!({"daily": 9})),
            ("skills", json!("pr")),
            ("lessons", json!(["a\nb"])),
            ("n\u{200b}ew", json!(1)),
        ] {
            assert_ne!(with(key, value.clone()), "", "{key} {value}");
        }
        let text = file().to_string();
        let twice = text.replacen('{', r#"{"purpose": "Fine", "#, 1);
        assert!(refusal("tide-watch", &twice).unwrap().contains("twice"));
        assert!(refusal("tide-watch", "{").is_some());
    }
}
