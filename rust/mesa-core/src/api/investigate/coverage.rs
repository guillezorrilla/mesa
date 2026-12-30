//! Local leads only. A matching line is not proof a test passed or that a case is absent.
use super::{Ask, Code, Kind, source};
use crate::api::{
    Check,
    contract::{operation, same_path},
};
use crate::decisions::guardrail::patterns::secret_in;
use crate::git::test_file::test_file;
use crate::projects::files::checked_file;
use crate::shared::{formats::yaml, process};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

const SECONDS: u64 = 4;
const LARGEST: u64 = 1 << 20;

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
    /// A test that would assert it, but is skipped or expected to fail.
    #[serde(skip_serializing_if = "Option::is_none")]
    skipped: Option<Reference>,
    /// Whether its status check passed on the captured response; none when it did not run there.
    check: Option<bool>,
    /// The behavior to verify when no test asserts it.
    gap: Option<String>,
}

#[derive(Clone, PartialEq, Serialize)]
struct Reference {
    path: String,
    line: usize,
    status: Option<u16>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    skipped: bool,
}

impl Coverage {
    pub fn summary(&self) -> String {
        let mut lines = vec!["Local test references (not run, coverage unverified):".to_owned()];
        for hit in &self.matches {
            let status = hit.status.map_or(String::new(), |n| format!(" HTTP {n}"));
            let skipped = if hit.skipped { " (skipped)" } else { "" };
            lines.push(format!("{}:{}{status}{skipped}", hit.path, hit.line));
        }
        let gaps: Vec<_> = self
            .cases
            .iter()
            .filter_map(|case| Some((case.gap.as_ref()?, case.skipped.as_ref())))
            .collect();
        for (gap, skipped) in gaps.iter().take(8) {
            lines.push(match skipped {
                Some(hit) => format!("Only skipped at {}:{}: {gap}", hit.path, hit.line),
                None => format!("No matching assertion found: {gap}"),
            });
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

/// A test file whose name can be shown.
fn candidate(file: &str) -> bool {
    file.len() <= 180
        && file
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_./-".contains(&b))
        && !file.split('/').any(|s| s.starts_with('.'))
        && test_file(file)
        && !sensitive_path(file)
}

/// Whether a test's route is the request's. Two record numbers in one place name one operation.
fn same_route(path: &str, route: &str) -> bool {
    let number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let mut parts = path.split('/');
    let route: Vec<_> = route
        .split('/')
        .map(|part| match parts.next() {
            Some(own) if number(own) && number(part) => own,
            _ => part,
        })
        .collect();
    let route = route.join("/");
    same_path(path, &route) || same_path(&route, path)
}

/// The requests of one test file. A file that cannot be read whole proves nothing.
fn requests(
    root: &str,
    file: &str,
    method: &str,
    path: &str,
    deadline: Instant,
) -> Option<Vec<Reference>> {
    let text = checked_file(root, file)
        .and_then(Result::ok)
        .filter(|at| std::fs::metadata(at).is_ok_and(|meta| meta.len() <= LARGEST))
        .and_then(|at| std::fs::read_to_string(at).ok())
        .unwrap_or_default();
    Some(
        source::scan(
            file,
            &text,
            method,
            &|route| same_route(path, route),
            deadline,
        )?
        .into_iter()
        .map(|found| Reference {
            path: file.to_owned(),
            line: found.line,
            status: found.status,
            skipped: found.skipped,
        })
        .collect(),
    )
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
    let mut skipped = BTreeMap::new();
    // The path stays in this process. Only a standard HTTP method goes into argv.
    let mut args = vec![
        "-C",
        &code.root,
        "-c",
        "core.fsmonitor=false",
        "grep",
        "--untracked",
        "--no-recurse-submodules",
        "--no-textconv",
        "--no-color",
        "-I",
        "-l",
        "-i",
        "-F",
        "-e",
        &method,
    ];
    if method == "get" {
        // These clients send a GET without naming it.
        for client in ["fetch", "request", "inject", "axios"] {
            args.extend(["-e", client]);
        }
    }
    args.extend(["--", "*test*", "*spec*", "*Test.*", "*Tests.*", "*Spec.*"]);
    let deadline = Instant::now() + Duration::from_secs(SECONDS);
    let mut files = vec![];
    let ended = process::run_lines("git", &args, SECONDS, &|| false, &mut |raw| {
        files.extend(
            std::str::from_utf8(raw)
                .ok()
                .filter(|file| candidate(file))
                .map(str::to_owned),
        );
    })
    .ok()?;
    if !matches!(ended, process::Lines::Ended(Some(0 | 1), _)) {
        return None;
    }
    for file in &files {
        // Half a search would name gaps that a later file covers.
        if Instant::now() >= deadline {
            return None;
        }
        for hit in requests(&code.root, file, &method, path, deadline)? {
            let status = hit.status.filter(|status| missing.contains(status));
            if let Some(status) = status.filter(|_| !hit.skipped) {
                missing.remove(&status);
                covered.insert(status, hit.clone());
                matches.insert(0, hit);
                matches.truncate(6);
                continue;
            }
            if let Some(status) = status {
                skipped.entry(status).or_insert_with(|| hit.clone());
            }
            if matches.len() < 6 && !matches.contains(&hit) {
                matches.push(hit);
            }
        }
    }
    if Instant::now() >= deadline {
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
                skipped: skipped.remove(&status).filter(|_| test.is_none()),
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
