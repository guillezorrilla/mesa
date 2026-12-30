//! Local leads only. A matching line is not proof a test passed or that a case is absent.
use super::{Ask, Code, Kind};
use crate::api::{
    Check,
    contract::{operation, same_path},
};
use crate::decisions::guardrail::patterns::secret_in;
use crate::projects::files::checked_file;
use crate::shared::{formats::yaml, process};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
pub(super) struct Coverage {
    checkout: String,
    matches: Vec<Reference>,
    cases: Vec<Case>,
}

/// One status the contract, a check or the response names.
#[derive(Serialize)]
struct Case {
    status: u16,
    name: &'static str,
    /// A repository test that asserts it. Mesa found it and did not run it.
    test: Option<Reference>,
    /// Whether its status check passed on the captured response; none when it did not run there.
    check: Option<bool>,
    /// The behavior to verify when no test asserts it.
    gap: Option<String>,
}

#[derive(Clone, Serialize)]
struct Reference {
    path: String,
    line: usize,
    status: Option<u16>,
}

impl Coverage {
    pub fn summary(&self) -> String {
        let mut lines = vec!["Local test references (not run, coverage unverified):".to_owned()];
        for hit in &self.matches {
            let status = hit.status.map_or(String::new(), |n| format!(" HTTP {n}"));
            lines.push(format!("{}:{}{status}", hit.path, hit.line));
        }
        let gaps: Vec<_> = self
            .cases
            .iter()
            .filter_map(|case| case.gap.as_ref())
            .collect();
        for gap in gaps.iter().take(8) {
            lines.push(format!("No matching assertion found: {gap}"));
        }
        if gaps.len() > 8 {
            lines.push(format!("{} more gaps in API Studio.", gaps.len() - 8));
        }
        lines.join("\n")
    }
}

fn contract(root: &str, file: &str, method: &str, path: &str) -> Option<Vec<u16>> {
    if ![".json", ".yaml", ".yml"]
        .iter()
        .any(|ext| file.ends_with(ext))
    {
        return None;
    }
    let file = checked_file(root, file)?.ok()?;
    if std::fs::metadata(&file).ok()?.len() > 8 << 20 {
        return None;
    }
    let text = std::fs::read_to_string(file).ok()?;
    let doc = serde_json::from_str::<Value>(&text)
        .ok()
        .or_else(|| yaml::parse(&text))?;
    if !doc["openapi"].as_str()?.starts_with("3.") {
        return None;
    }
    let responses = operation(&doc, method, path)?["responses"].as_object()?;
    Some(
        responses
            .keys()
            .filter_map(|code| code.parse().ok())
            .filter(|code| (100..=599).contains(code))
            .collect(),
    )
}

fn test_file(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or_default();
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    if !matches!(
        extension,
        "js" | "jsx"
            | "ts"
            | "tsx"
            | "mts"
            | "mjs"
            | "py"
            | "rb"
            | "go"
            | "rs"
            | "php"
            | "java"
            | "cs"
            | "kt"
            | "swift"
            | "exs"
            | "scala"
    ) {
        return false;
    }
    file.split('/')
        .any(|dir| matches!(dir, "test" | "tests" | "spec" | "specs" | "__tests__"))
        || stem.starts_with("test_")
        || [".test", ".spec", "_test", "_spec", "Test", "Tests", "Spec"]
            .iter()
            .any(|end| stem.ends_with(end))
}

fn source_line(raw: &[u8]) -> Option<(&str, usize, &str)> {
    if raw.len() > 4096 {
        return None;
    }
    let mut fields = std::str::from_utf8(raw).ok()?.splitn(3, '\0');
    let file = fields.next()?;
    let line = fields.next()?.parse().ok()?;
    Some((file, line, fields.next()?.trim()))
}

fn unquoted(separator: char) -> impl FnMut(char) -> bool {
    let mut quote = None;
    let mut escaped = false;
    move |ch| {
        if escaped {
            escaped = false;
        } else if let Some(end) = quote {
            if ch == end {
                quote = None;
            } else if ch == '\\' {
                escaped = true;
            }
        } else if matches!(ch, '\'' | '"' | '`') {
            quote = Some(ch);
        } else {
            return ch == separator;
        }
        false
    }
}

fn reference(
    file: &str,
    line: usize,
    text: &str,
    method: &str,
    path: &str,
) -> Option<(Reference, bool)> {
    if file.len() > 180
        || !file
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_./-".contains(&b))
        || file.split('/').any(|s| s.starts_with('.'))
        || !test_file(file)
        || sensitive_path(file)
        || ["//", "#", "*"]
            .iter()
            .any(|prefix| text.starts_with(prefix))
    {
        return None;
    }
    // A route can match without an HTTP assertion in the same statement.
    text.split_inclusive(unquoted(';')).find_map(|statement| {
        let tokens: Vec<_> = statement
            .split(|c: char| !c.is_ascii_alphanumeric() && !"/_{}:-".contains(c))
            .filter(|s| !s.is_empty())
            .collect();
        let operation = tokens.windows(2).position(|pair| {
            pair[0].eq_ignore_ascii_case(method)
                && (same_path(path, pair[1]) || same_path(pair[1], path))
        })?;
        let tail = &tokens[operation + 2..];
        let status = tail.windows(2).enumerate().find_map(|(i, pair)| {
            let status = match pair[0] {
                "expect" | "assertStatus" | "status" | "status_code" => pair[1],
                "toBe" if i > 0 && tail[i - 1] == "status" => pair[1],
                _ => return None,
            };
            status
                .parse()
                .ok()
                .filter(|code| (100..=599).contains(code))
        });
        let hit = Reference {
            path: file.to_owned(),
            line,
            status,
        };
        // A terminated statement still includes its semicolon.
        Some((hit, status.is_none() && statement.ends_with(')')))
    })
}

fn chained_status(statement: &str) -> Option<u16> {
    statement.split(unquoted('.')).skip(1).find_map(|call| {
        let (arg, _) = call.strip_prefix("expect(")?.split_once(')')?;
        arg.trim()
            .parse()
            .ok()
            .filter(|code| (100..=599).contains(code))
    })
}

fn sensitive_path(path: &str) -> bool {
    secret_in(path.as_bytes()).is_some() || path.split('/').any(crate::api::sensitive)
}

fn behavior(status: u16) -> &'static str {
    match status {
        200..=299 => "Valid request",
        400 | 422 => "Invalid input at the validation boundary",
        401 => "Missing credentials",
        403 => "Insufficient permission",
        404 => "Unknown resource",
        409 => "Conflict with the current state",
        429 => "Rate limit reached",
        500..=599 => "Backend failure",
        _ => "Reproduce the response",
    }
}

pub(super) fn find(ask: &Ask, code: &Code) -> Option<Coverage> {
    if ask.kind != Kind::Tests || ask.sent.is_some() {
        return None;
    }
    let request = ask.request.as_ref()?;
    let method = request.method.to_ascii_lowercase();
    if !matches!(
        method.as_str(),
        "get" | "post" | "put" | "patch" | "delete" | "head" | "options" | "trace"
    ) {
        return None;
    }
    let path = super::sanitize::parts(&request.url).1.trim_end_matches('/');
    if !path.starts_with('/') || path.len() > 512 {
        return None;
    }
    let mut expected = ask
        .contract
        .as_ref()
        .and_then(|file| contract(&code.root, file, &method, path))
        .unwrap_or_default()
        .into_iter()
        .collect::<BTreeSet<_>>();
    for test in &request.checks {
        if let Check::Status(status) = test {
            expected.insert(*status);
        }
    }
    let observed = ask.response.as_ref().map(|r| r.status);
    let mut missing = expected.clone();
    missing.extend(observed);
    let mut matches = vec![];
    let mut covered = BTreeMap::new();
    // The path stays in this process. Only a standard HTTP method goes into argv.
    let args = [
        "-C",
        &code.root,
        "-c",
        "core.fsmonitor=false",
        "grep",
        "--untracked",
        "--no-recurse-submodules",
        "--no-textconv",
        "--no-color",
        "-A2",
        "-I",
        "-n",
        "-z",
        "-i",
        "-F",
        "-e",
        &method,
        "--",
        "*test*",
        "*spec*",
        "*Test.*",
        "*Tests.*",
        "*Spec.*",
    ];
    let mut record = |hit: Reference| {
        if let Some(status) = hit.status.filter(|status| missing.remove(status)) {
            covered.insert(status, hit.clone());
            matches.insert(0, hit);
            matches.truncate(6);
        } else if matches.len() < 6 {
            matches.push(hit);
        }
    };
    // Follow only contiguous chained calls. Keep the link on the route line.
    let mut pending: Option<(Reference, usize)> = None;
    let ended = process::run_lines("git", &args, 4, &|| false, &mut |raw| {
        let Some((file, line, text)) = source_line(raw) else {
            return;
        };
        if let Some((mut hit, next)) = pending.take() {
            let setup = text.starts_with(".send(") || text.starts_with(".set(");
            if hit.path == file && line == next && (setup || text.starts_with(".expect(")) {
                let statement = text
                    .split_inclusive(unquoted(';'))
                    .next()
                    .unwrap_or_default();
                hit.status = chained_status(statement);
                if hit.status.is_none() && setup && line == hit.line + 1 && statement.ends_with(')')
                {
                    pending = Some((hit, line + 1));
                    return;
                }
            }
            record(hit);
        }
        if let Some((hit, continues)) = reference(file, line, text, &method, path) {
            if continues {
                pending = Some((hit, line + 1));
            } else {
                record(hit);
            }
        }
    })
    .ok()?;
    if let Some((hit, _)) = pending {
        record(hit);
    }
    if !matches!(ended, process::Lines::Ended(Some(0 | 1), _)) {
        return None;
    }
    let ran = |status: u16| {
        let label = format!("Status equals {status}");
        let outcomes = &ask.response.as_ref()?.outcomes;
        Some(outcomes.iter().find(|o| o.label == label)?.passed)
    };
    let cases = observed
        .into_iter()
        .chain(expected.iter().copied().filter(|s| Some(*s) != observed))
        .map(|status| {
            let name = behavior(status);
            let test = covered.remove(&status);
            let gap = test.is_none().then(|| {
                if expected.contains(&status) {
                    format!("{name}, expect HTTP {status}.")
                } else {
                    format!("{name}, observed HTTP {status}. Verify the expected status.")
                }
            });
            Case {
                status,
                name,
                test,
                check: ran(status),
                gap,
            }
        })
        .collect();
    Some(Coverage {
        checkout: code.root.clone(),
        matches,
        cases,
    })
}
