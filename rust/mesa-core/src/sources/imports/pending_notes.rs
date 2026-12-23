//! sources/pending-notes.ts `pendingImportNotes`: the notes a changed-only refresh still owes,
//! `{project, url}` each, in the profile's pending-import-notes.yaml.

use std::path::Path;

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::shared::formats::schema::*;

fn schema() -> S {
    crate::shared::formats::schema::list(obj(vec![
        ("project", text()),
        ("url", Pattern(is_url, "Invalid URL")),
    ]))
}

/// `z.string().url()`: a link `new URL` reads; one the reader does not vouch for passes.
fn is_url(s: &str) -> bool {
    !matches!(crate::shared::net::web_url::parse(s), Some(Err(())))
        && s.split_once(':')
            .is_some_and(|(scheme, _)| !scheme.is_empty())
}

/// `readYaml(file, schema)`, `[]` with no file: the ledger, or core's invalid_config.
fn read(file: &Path) -> Result<Vec<Value>, Failure> {
    let shown = file.display();
    let Ok(raw) = std::fs::read(file) else {
        return Ok(Vec::new());
    };
    let refused = |m: String| Failure::new("invalid_config", m);
    let text = String::from_utf8(raw).map_err(|_| refused(format!("{shown}: not valid YAML")))?;
    let value = crate::shared::formats::yaml::parse(&text)
        .ok_or_else(|| refused(format!("{shown}: not valid YAML")))?;
    match check(&schema(), Some(&value)) {
        Ok(parsed) => Ok(parsed
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()),
        Err(issues) => Err(invalid_config(&shown.to_string(), &issues)),
    }
}

/// `list(project)`: the URLs `project` still owes notes for, in the ledger's order.
pub fn list(file: &Path, project: &str) -> Result<Vec<String>, Failure> {
    Ok(read(file)?
        .iter()
        .filter(|r| r["project"] == project)
        .filter_map(|r| r["url"].as_str().map(str::to_owned))
        .collect())
}

/// `add` (or `complete`, `add` false) of `urls` for `project`, under the file's lock: its other
/// projects' first, then its own; written 0600 as `changeYaml` writes. Nothing with no URLs.
pub fn change(file: &Path, project: &str, urls: &[String], add: bool) -> Result<(), Failure> {
    if urls.is_empty() {
        return Ok(());
    }
    let what = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let lock = Path::new(&format!("{}.lock", file.display())).to_path_buf();
    let busy = || crate::shared::state::locked_by(&what, &lock, &what);
    crate::shared::state::locked(file, || {
        let all = read(file)?;
        let mut pending: Vec<String> = all
            .iter()
            .filter(|r| r["project"] == project)
            .filter_map(|r| r["url"].as_str().map(str::to_owned))
            .collect();
        for url in urls {
            match pending.iter().position(|u| u == url) {
                Some(at) if !add => {
                    pending.remove(at);
                }
                None if add => pending.push(url.clone()),
                _ => {}
            }
        }
        let next: Vec<Value> = all
            .into_iter()
            .filter(|r| r["project"] != project)
            .chain(
                pending
                    .iter()
                    .map(|url| json!({"project": project, "url": url})),
            )
            .collect();
        let text = crate::shared::formats::yaml::write(&Value::Array(next), None);
        crate::shared::state::write_atomic(file, text.as_bytes(), 0o600).ok_or_else(busy)
    })
    .unwrap_or_else(|| Err(busy()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_each_projects_urls_and_refuses_a_bad_ledger() {
        let dir = std::env::temp_dir().join(format!("pending-notes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("pending-import-notes.yaml");
        let urls = |u: &[&str]| u.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        change(
            &file,
            "tide",
            &urls(&["https://a.test/1", "https://a.test/2"]),
            true,
        )
        .unwrap();
        change(&file, "reef", &urls(&["https://a.test/3"]), true).unwrap();
        change(&file, "tide", &urls(&["https://a.test/1"]), false).unwrap();
        assert_eq!(list(&file, "tide").unwrap(), urls(&["https://a.test/2"]));
        assert_eq!(list(&file, "reef").unwrap(), urls(&["https://a.test/3"]));
        std::fs::write(&file, "- project: tide\n").unwrap();
        let refused = list(&file, "tide").unwrap_err();
        assert_eq!(refused.code, "invalid_config");
        assert!(
            refused
                .message
                .starts_with(&format!("{}: 0.url: ", file.display()))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
