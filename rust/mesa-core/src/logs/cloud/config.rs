//! Cloud Logs' settings in the profile's config (logs/gcp-config.ts): the names, ids and filters
//! `logs.gcp` and saved views take, their schemas, and setup's issues in core's words.

use serde_json::{Map, Value, json};

use crate::shared::formats::schema::*;

/// gcp-config.ts `ENV_NAME`: `/^[A-Za-z0-9][\w-]*$/`.
pub fn env_name(name: &str) -> bool {
    let b = name.as_bytes();
    b.first().is_some_and(u8::is_ascii_alphanumeric)
        && b[1..]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// gcp-config.ts `GCP_PROJECT`: `/^[A-Za-z0-9][\w.:-]{0,127}$/`.
pub fn gcp_project(id: &str) -> bool {
    let b = id.as_bytes();
    b.first().is_some_and(u8::is_ascii_alphanumeric)
        && b.len() <= 128
        && b[1..]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || b"_.:-".contains(&c))
}

/// gcp-config.ts `filterProblem`: why `filter` is not one Logging expression; `None` when it is.
pub fn filter_problem(filter: &str) -> Option<&'static str> {
    let (mut depth, mut quote) = (0i64, false);
    let units: Vec<u16> = filter.encode_utf16().collect();
    let mut i = 0;
    while i < units.len() {
        let c = units[i];
        if quote {
            if c == u16::from(b'\\') {
                i += 1;
            } else if c == u16::from(b'"') {
                quote = false;
            }
        } else if c == u16::from(b'"') {
            quote = true;
        } else if c == u16::from(b'(') {
            depth += 1;
        } else if c == u16::from(b')') {
            depth -= 1;
            if depth < 0 {
                return Some("closes a parenthesis it did not open");
            }
        }
        i += 1;
    }
    if quote {
        Some("leaves a quote open")
    } else if depth != 0 {
        Some("leaves a parenthesis open")
    } else {
        None
    }
}

/// gcp-config.ts `CLOUD_SEVERITIES`.
pub const CLOUD_SEVERITIES: &[&str] = &[
    "default",
    "debug",
    "info",
    "notice",
    "warning",
    "error",
    "critical",
    "alert",
    "emergency",
];

/// gcp-config.ts `CloudServiceRef`: `/^[^/\s]+\/[^/\s].*$/` (`.` stops at a line end).
pub fn service_ref(s: &str) -> bool {
    let space = |c: char| crate::shared::formats::schema::is_js_space(c) || c == '/';
    let Some((head, tail)) = s.split_once('/') else {
        return false;
    };
    !head.is_empty()
        && !head.chars().any(space)
        && tail.chars().next().is_some_and(|c| !space(c))
        && !tail
            .chars()
            .any(|c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
}

/// gcp-config.ts `LoggingFilter`: trimmed, not empty, one Logging expression.
pub fn logging_filter() -> S {
    Judge(
        Box::new(MinSaid(
            Box::new(Text {
                trim: true,
                min: 1,
                max: usize::MAX,
            }),
            "must be a Logging filter",
        )),
        |f| {
            Some(format!(
                "must be one Logging filter: it {}",
                filter_problem(f.as_str()?)?
            ))
        },
    )
}

/// `GCP_PROJECT` as a schema, in core's words.
fn project_id() -> S {
    Pattern(gcp_project, "must be a GCP project id")
}

/// gcp-config.ts `CloudViewSchema`'s fields, `name` first.
pub fn view_fields(name: bool) -> Vec<(&'static str, S)> {
    let mut fields = Vec::new();
    if name {
        fields.push((
            "name",
            Text {
                trim: true,
                min: 1,
                max: 60,
            },
        ));
    }
    fields.extend([
        (
            "env",
            opt(Pattern(
                env_name,
                "Invalid string: must match pattern /^[A-Za-z0-9][\\w-]*$/",
            )),
        ),
        (
            "services",
            opt(list(Pattern(service_ref, "must be <project>/<name>"))),
        ),
        ("severity", opt(Enum(CLOUD_SEVERITIES))),
        (
            "text",
            opt(Text {
                trim: false,
                min: 1,
                max: usize::MAX,
            }),
        ),
        ("fields", opt(record(text()))),
        ("filter", opt(logging_filter())),
        ("projects", opt(list(project_id()))),
        (
            "metric",
            opt(Text {
                trim: false,
                min: 1,
                max: usize::MAX,
            }),
        ),
    ]);
    fields
}

/// gcp-config.ts `GcpLogsSchema`.
pub fn gcp_schema() -> S {
    obj(vec![
        (
            "projects",
            MinSaid(
                Box::new(Items(Box::new(project_id()), 1, usize::MAX)),
                "must name at least one GCP project",
            ),
        ),
        (
            "envs",
            def(KeyRecord(env_name, Box::new(logging_filter())), json!({})),
        ),
        (
            "service",
            opt(Pattern(
                service_label,
                "must be a label path such as resource.labels.container_name",
            )),
        ),
    ])
}

/// `/^[A-Za-z_]\w*(\.[\w-]+)*$/`: a label path such as resource.labels.container_name.
fn service_label(path: &str) -> bool {
    let mut parts = path.split('.');
    let head = parts.next().unwrap_or_default().as_bytes();
    let word = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
    head.first()
        .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        && head.iter().all(word)
        && parts.all(|p| !p.is_empty() && p.bytes().all(|b| word(&b) || b == b'-'))
}

/// `parseWith(GcpLogsSchema, ...)`'s issues for setup's projects and envs (`service` comes from a
/// config that passed): each a path and core's message, in zod's order.
pub fn gcp_issues(projects: &[String], envs: &Map<String, Value>) -> Vec<(String, String)> {
    let mut issues: Vec<(String, String)> = projects
        .iter()
        .enumerate()
        .filter(|(_, p)| !gcp_project(p))
        .map(|(i, _)| (format!("projects.{i}"), "must be a GCP project id".into()))
        .collect();
    if projects.is_empty() {
        issues.push((
            "projects".into(),
            "must name at least one GCP project".into(),
        ));
    }
    for (name, filter) in envs {
        let path = format!("envs.{name}");
        let filter = js_trim(filter.as_str().unwrap_or_default());
        if !env_name(name) {
            issues.push((path, "Invalid key in record".into()));
        } else if filter.is_empty() {
            issues.push((path, "must be a Logging filter".into()));
        } else if let Some(problem) = filter_problem(filter) {
            issues.push((path, format!("must be one Logging filter: it {problem}")));
        }
    }
    issues
}

/// A JS object's own key order: array indexes first, ascending, then the rest as added; a
/// `__proto__` key set by assignment is no key.
pub fn js_object(pairs: Vec<(String, Value)>) -> Map<String, Value> {
    let index = |k: &str| {
        (k == "0"
            || (!k.starts_with('0') && !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit())))
        .then(|| k.parse::<u64>().ok().filter(|n| *n < u64::from(u32::MAX)))
        .flatten()
    };
    let mut map = Map::new();
    for (k, v) in pairs.into_iter().filter(|(k, _)| k != "__proto__") {
        map.insert(k, v);
    }
    let mut keys: Vec<(Option<u64>, String)> = map.keys().map(|k| (index(k), k.clone())).collect();
    keys.sort_by_key(|(i, _)| i.map_or((1, 0), |n| (0, n)));
    keys.into_iter()
        .map(|(_, k)| {
            let v = map[&k].clone();
            (k, v)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_key_order_and_setup_issues() {
        let pairs = ["b", "10", "__proto__", "1", "a"].map(|k| (k.to_owned(), json!(k)));
        let keys: Vec<String> = js_object(pairs.to_vec()).keys().cloned().collect();
        assert_eq!(keys, ["1", "10", "b", "a"]);
        let envs = js_object(vec![
            ("b@d".into(), json!("x")),
            ("ok".into(), json!(" ( ")),
        ]);
        let issues = gcp_issues(&[], &envs);
        assert_eq!(issues[0].1, "must name at least one GCP project");
        assert_eq!(
            issues[2].1,
            "must be one Logging filter: it leaves a parenthesis open"
        );
        assert!(service_label("resource.labels.container-x") && !service_label("1a"));
    }
}
