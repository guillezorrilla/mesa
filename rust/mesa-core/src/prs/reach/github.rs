//! GitHub asked through one `gh api graphql` call (github-graphql.ts `ghGraphql`), and its JSON read.

use serde_json::Value;

use crate::prs::reach::failure::ReadFailure;

/// `ghGraphql`, as the account `repo` uses: strings as `-f`, so a repo named `2048` stays a string and an `@file` value is
/// never read; integers as `-F`. 30 s; past it, core's `timeout`.
pub fn gh_graphql(
    repo: &str,
    query: &str,
    strings: &[(&str, &str)],
    ints: &[(&str, f64)],
) -> Result<Value, ReadFailure> {
    let mut args = vec![
        "api".to_owned(),
        "graphql".into(),
        "-f".into(),
        format!("query={query}"),
    ];
    for (k, v) in strings {
        args.extend(["-f".to_owned(), format!("{k}={v}")]);
    }
    for (k, v) in ints {
        args.extend([
            "-F".to_owned(),
            format!(
                "{k}={}",
                crate::shared::formats::js_json::number_text(v.trunc())
            ),
        ]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let ran = crate::code::programs::gh(repo, &args, 30).ok_or(("timeout", None))?;
    crate::prs::reach::failure::json_of(ran)
}

/// `repoVars`: `owner/name` as the GraphQL variables.
pub fn repo_vars(repo: &str) -> (&str, &str) {
    let mut parts = repo.split('/');
    (
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or_default(),
    )
}

/// A response's `data` reached by `path`, or invalid-data.
pub(crate) fn at<'a>(raw: &'a Value, path: &[&str]) -> Result<&'a Value, ReadFailure> {
    let mut v = raw.get("data").ok_or(("invalid-data", None))?;
    for k in path {
        v = v
            .get(*k)
            .filter(|v| !v.is_null())
            .ok_or(("invalid-data", None))?;
    }
    Ok(v)
}

/// `Nodes(...)`: `{nodes: [...]}`.
pub(crate) fn nodes(v: &Value) -> Option<&Vec<Value>> {
    v.as_object()?.get("nodes")?.as_array()
}

pub(crate) fn text(v: &Value, key: &str) -> Option<String> {
    Some(v.as_object()?.get(key)?.as_str()?.to_owned())
}

/// `Login`: a deleted account's null author is `ghost`.
pub(crate) fn login(v: &Value, key: &str) -> Option<String> {
    match v.as_object()?.get(key)? {
        Value::Null => Some("ghost".into()),
        a => text(a, "login"),
    }
}

/// A nullable integer.
pub(crate) fn line_of(v: &Value) -> Option<Value> {
    match v {
        Value::Null => Some(Value::Null),
        Value::Number(n) if n.as_f64()?.fract() == 0.0 => Some(v.clone()),
        _ => None,
    }
}
