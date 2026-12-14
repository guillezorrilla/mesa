//! What changes when an agent in a Mesa window reads Cloud Logs (logs/cloud-service.ts): who calls
//! (sessions/window/caller.ts `callerOf`), the prod gate its read passes, what it reads masked
//! (mask.ts) and the queries an Ask's run keeps.

use std::io::Write;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;

/// gcp-config.ts `PROD_ASK`.
const PROD_ASK: &str = "Entries Ask reads are sent to the model";

/// `Caller`: whether mesa runs in a Mesa window, and the run session whose it is.
pub struct Caller {
    pub in_window: bool,
    pub run: Option<String>,
}

/// `callerOf`: `None` where the window's session record does not read (store.find throws).
pub fn caller(call: &Call) -> Option<Caller> {
    caller_read(call).ok()
}

/// `callerOf`, or what store.find throws for a window's session record that does not read.
pub fn caller_read(call: &Call) -> Result<Caller, crate::output::Failure> {
    let Some(id) = crate::profile::window_id() else {
        return Ok(Caller {
            in_window: false,
            run: None,
        });
    };
    let profile = crate::profile::current(call);
    let window_profile = std::env::var_os("MESA_PROFILE")
        .map_or_else(|| profile.clone(), |p| p.to_string_lossy().into_owned());
    let mut run = None;
    if window_profile == profile {
        let dir = crate::profile::path_of(call, "sessions");
        let dir = std::path::Path::new(&dir);
        let record = match crate::records::find(dir, &id) {
            Some(Ok(record)) => record,
            _ => return Err(crate::units::profile_paths::unreadable(dir, &id)),
        };
        if record.is_some_and(|r| r.get("kind").and_then(Value::as_str) == Some("run")) {
            run = Some(id);
        }
    }
    Ok(Caller {
        in_window: true,
        run,
    })
}

/// gcp-config.ts `PROD_WORD`: `/(^|[^a-z0-9])prod(uction)?($|[^a-z])/i`.
pub fn prod_word(filter: &str) -> bool {
    let chars: Vec<char> = filter.chars().collect();
    let lower: Vec<char> = chars.iter().map(|c| c.to_ascii_lowercase()).collect();
    let at = |i: usize, word: &str| {
        word.chars()
            .enumerate()
            .all(|(k, w)| lower.get(i + k) == Some(&w))
    };
    let end = |i: usize| lower.get(i).is_none_or(|c| !c.is_ascii_lowercase());
    (0..chars.len()).any(|i| {
        (i == 0 || !lower[i - 1].is_ascii_alphanumeric())
            && at(i, "prod")
            && (end(i + 4) || (at(i + 4, "uction") && end(i + 10)))
    })
}

/// `readsProd`: the prod env, or every env when one is prod.
pub fn reads_prod(gcp: &Value, env: Option<&str>) -> bool {
    env == Some("prod")
        || (env.unwrap_or(crate::cloud_query::ALL_ENVS) == crate::cloud_query::ALL_ENVS
            && crate::cloud_query::envs(gcp).contains_key("prod"))
}

/// `prodGate` with no `allowProd`: a read of prod from a project not confirmed yet is
/// needs_approval.
pub fn prod_gate(
    call: &Call,
    config: &Value,
    filters: &Map<String, Value>,
    prod_env: bool,
) -> Result<(), ExitCode> {
    match prod_gate_allowing(call, config, filters, prod_env, false) {
        Some(Err(code)) => Err(code),
        _ => Ok(()),
    }
}

/// `prodGate` with `allowProd` (`allow`, a person's: never one from a Mesa window): the projects
/// not confirmed yet are kept in logs.prodAsk through config set.
pub fn prod_gate_allowing(
    call: &Call,
    config: &Value,
    filters: &Map<String, Value>,
    prod_env: bool,
    allow: bool,
) -> Option<Result<(), ExitCode>> {
    let asked: Vec<&str> = config["logs"]["prodAsk"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let prod = prod_env || filters.values().any(|f| f.as_str().is_some_and(prod_word));
    let unasked: Vec<&str> = filters
        .keys()
        .map(String::as_str)
        .filter(|p| !asked.contains(p))
        .collect();
    if !prod || unasked.is_empty() {
        return Some(Ok(()));
    }
    if allow {
        let mut kept: Vec<Value> = asked.iter().map(|p| json!(p)).collect();
        kept.extend(unasked.iter().map(|p| json!(p)));
        return crate::config_set::set(call, "logs.prodAsk", json!(kept)).map(|set| set.map(drop));
    }
    let message = format!(
        "{PROD_ASK}: confirm once for {} with --allow-prod",
        unasked.join(", ")
    );
    let details = json!({"reason": "prod_ask", "projects": unasked});
    Some(Err(crate::output::fail_with(
        call.json,
        "needs_approval",
        &message,
        Some(details),
    )))
}

/// `forAgent`: what an agent reads is masked unless logs.mask is off.
pub fn masks(caller: &Caller, config: &Value) -> bool {
    caller.in_window && config["logs"]["mask"] != json!(false)
}

/// `keepQueries`: an Ask's run keeps each project's filter it read, one JSON line each;
/// `None` where the runs folder is missing (appendFileSync throws).
pub fn keep_queries(
    call: &Call,
    caller: &Caller,
    filters: &Map<String, Value>,
    own: &Value,
) -> Option<()> {
    let Some(run) = &caller.run else {
        return Some(());
    };
    let dir = crate::profile::path_of(call, "runs");
    let file = std::path::Path::new(&dir).join(format!("{run}.queries.jsonl"));
    use std::os::unix::fs::OpenOptionsExt;
    let mut out = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(file)
        .ok()?;
    for (project, filter) in filters {
        let line = json!({"project": project, "filter": filter, "own": own});
        out.write_all(format!("{}\n", crate::js_json::compact(&line)).as_bytes())
            .ok()?;
    }
    Some(())
}

/// Whether `c` is a regex `\w` character (ASCII, no `u` flag).
fn word(c: Option<&char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
}

/// `/[\w.+-]+@[\w-]+(?:\.[\w-]+)+/g` at `i`: where the match ends.
fn email_at(s: &[char], i: usize) -> Option<usize> {
    let local = |c: &char| word(Some(c)) || ".+-".contains(*c);
    let host = |c: &char| word(Some(c)) || *c == '-';
    let run =
        |from: usize, f: &dyn Fn(&char) -> bool| s[from..].iter().take_while(|c| f(c)).count();
    let l = run(i, &local);
    if l == 0 || s.get(i + l) != Some(&'@') {
        return None;
    }
    let mut at = i + l + 1;
    let h = run(at, &host);
    if h == 0 {
        return None;
    }
    at += h;
    let mut parts = 0;
    while s.get(at) == Some(&'.') {
        let n = run(at + 1, &host);
        if n == 0 {
            break;
        }
        at += 1 + n;
        parts += 1;
    }
    (parts > 0).then_some(at)
}

/// How many `f` characters run from `at`, up to `max + 1`.
fn count(s: &[char], at: usize, max: usize, f: impl Fn(&char) -> bool) -> usize {
    s.get(at..)
        .unwrap_or_default()
        .iter()
        .take(max + 1)
        .take_while(|c| f(c))
        .count()
}

/// `/\b(?:[0-9a-f]{1,4}:){3,7}[0-9a-f]{1,4}\b/gi` or `/\b(?:\d{1,3}\.){3}\d{1,3}\b/g` at `i`:
/// groups of 1 to `max` `digit`s each ended by `sep`, then a last group at a word's end.
fn address_at(
    s: &[char],
    i: usize,
    digit: fn(&char) -> bool,
    max: usize,
    sep: char,
    groups: (usize, usize),
) -> Option<usize> {
    if !digit(&s[i]) || (i > 0 && word(s.get(i - 1))) {
        return None;
    }
    let mut ends = vec![i];
    while ends.len() <= groups.1 {
        let at = *ends.last()?;
        let n = count(s, at, max, digit);
        if n == 0 || n > max || s.get(at + n) != Some(&sep) {
            break;
        }
        ends.push(at + n + 1);
    }
    for k in (groups.0..ends.len()).rev() {
        let at = ends[k];
        let n = count(s, at, max, digit);
        if (1..=max).contains(&n) && !word(s.get(at + n)) {
            return Some(at + n);
        }
    }
    None
}

/// Each match `find` gives, left to right, replaced by `with`.
fn replace(text: &str, with: &str, find: impl Fn(&[char], usize) -> Option<usize>) -> String {
    let s: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < s.len() {
        match find(&s, i) {
            Some(end) if end > i => {
                out.push_str(with);
                i = end;
            }
            _ => {
                out.push(s[i]);
                i += 1;
            }
        }
    }
    out
}

/// mask.ts `maskText`: each email as `<email>` and each IP address as `<ip>`.
pub fn mask_text(text: &str) -> String {
    let hex: fn(&char) -> bool = |c| c.is_ascii_hexdigit();
    let digit: fn(&char) -> bool = |c| c.is_ascii_digit();
    let text = replace(text, "<email>", email_at);
    let text = replace(&text, "<ip>", |s, i| address_at(s, i, hex, 4, ':', (3, 7)));
    replace(&text, "<ip>", |s, i| {
        address_at(s, i, digit, 3, '.', (3, 3))
    })
}

/// mask.ts `maskEntry`: its service, message and context fields masked.
pub fn mask_entry(entry: &Value) -> Value {
    let mut entry = entry.clone();
    if let Some(service) = entry["service"].as_str().filter(|s| !s.is_empty()) {
        entry["service"] = json!(mask_text(service));
    }
    entry["message"] = json!(mask_text(entry["message"].as_str().unwrap_or_default()));
    if let Some(fields) = entry["fields"].as_object_mut() {
        for v in fields.values_mut() {
            *v = json!(mask_text(v.as_str().unwrap_or_default()));
        }
    }
    entry
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_and_prod() {
        assert_eq!(
            mask_text("mail a.b+c@x-y.co.uk at 10.0.0.12 and fe80:0:0:1:2 x 1.2.3.4567 a@b"),
            "mail <email> at <ip> and <ip> x 1.2.3.4567 a@b"
        );
        assert_eq!(mask_text("a:b:c:d: 1:2:3:4:5:6:7:8:9"), "<ip>: <ip>:9");
        assert!(prod_word("cluster=\"prod-1\"") && prod_word("PRODUCTION") && prod_word("x_prod"));
        assert!(!prod_word("products") && !prod_word("eprod") && !prod_word("productions"));
    }
}
