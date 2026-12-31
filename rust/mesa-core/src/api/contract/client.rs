//! A dependency-free JavaScript client and a command line around it, from names in the contract only.
use super::drift::{Operation, Routes};
use crate::decisions::guardrail::patterns::secret_in;
use serde_json::{Value, json};
use std::collections::HashSet;

const CLIENT: &str = include_str!("client.mjs");
const COMMAND: &str = include_str!("cli.mjs");

/// A method name: the operation ID when it is one, or the words of the method and path.
fn method_name(label: &str, op: &Operation, taken: &mut HashSet<String>) -> String {
    let plain = |id: &&String| {
        id.len() <= 64
            && id.starts_with(|c: char| c.is_ascii_alphabetic())
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && !matches!(id.as_str(), "list" | "help" | "constructor")
            && secret_in(id.as_bytes()).is_none()
    };
    let base = op.id.as_ref().filter(plain).cloned().unwrap_or_else(|| {
        let mut words = label
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty());
        let first = words.next().unwrap_or("call").to_ascii_lowercase();
        words.fold(first, |mut name, word| {
            name.push_str(&word[..1].to_ascii_uppercase());
            name.push_str(&word[1..]);
            name
        })
    });
    let mut name = base.clone();
    let mut nth = 2;
    while !taken.insert(name.clone()) {
        name = format!("{base}{nth}");
        nth += 1;
    }
    name
}

fn described(label: &str, op: &Operation) -> Value {
    let (method, path) = label.split_once(' ').expect("method and path");
    let safe = |name: &&str| secret_in(name.as_bytes()).is_none();
    let named = |rows: &std::collections::BTreeSet<(String, String)>, place: &str| {
        let rows = rows.iter().filter(|(at, _)| at == place);
        let names = rows.map(|(_, name)| name.as_str()).filter(safe);
        names.map(str::to_owned).collect::<Vec<_>>()
    };
    // A server prefix can hold a placeholder too, so the path itself says what it needs.
    let inside: Vec<String> = path
        .split('{')
        .skip(1)
        .filter_map(|part| Some(part.split_once('}')?.0.trim_end_matches('+').to_owned()))
        .collect();
    let mut required: Vec<String> = inside.iter().map(|name| format!("path.{name}")).collect();
    let mut places = vec![];
    for (at, place) in [("query", "query"), ("header", "headers")] {
        let needed = named(&op.required, at);
        required.extend(needed.iter().map(|name| format!("{place}.{name}")));
        let mut all = needed;
        all.extend(named(&op.optional, at));
        places.push(all);
    }
    if op.body {
        required.push("body".into());
    }
    let mut row = json!({"method":method,"url":path,"required":required,
        "path":inside,"query":places[0],"headers":places[1]});
    if let Some(media) = &op.media {
        row["type"] = json!(media);
    }
    row
}

/// The client, and the client with a command line.
pub(super) fn write(routes: &Routes) -> (String, String) {
    let mut taken = HashSet::new();
    let mut rows = String::from("{\n");
    for (label, op) in routes {
        let name = method_name(label, op, &mut taken);
        let codes: Vec<&str> = op.responses.iter().map(String::as_str).collect();
        rows.push_str(&format!("  // {label}"));
        if !codes.is_empty() {
            rows.push_str(&format!(". Responses: {}", codes.join(", ")));
        }
        if let Some(body) = &op.example {
            rows.push_str(&format!("\n  // Body such as {body}"));
        }
        rows.push_str(&format!("\n  {name}: {},\n", described(label, op)));
    }
    rows.push('}');
    let sdk = CLIENT.replacen("{/* operations */}", &rows, 1);
    let cli = format!("#!/usr/bin/env node\n{sdk}{COMMAND}");
    (sdk, cli)
}
