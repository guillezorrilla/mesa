//! `mesa projects clone` (projects/clone.ts `cloneProject`, project-url.ts `repositoryUrl`): a
//! Git HTTPS or SSH URL, or a mesa://clone?url= link, cloned into the profile's checkouts and
//! registered as `registerProject` with `create` does. No receipt: the action keeps none.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data, usage_error};
use crate::schema::{is_js_space, js_trim};

/// `repositoryUrl`: the URL to clone and its project slug, or core's usage message.
fn repository_url(input: &str) -> Result<(String, String), &'static str> {
    let mut source = js_trim(input).to_owned();
    if source.starts_with("mesa:") {
        let link = url::Url::parse(&source).map_err(|_| "invalid Mesa project link")?;
        let pairs: Vec<(String, String)> = link.query_pairs().into_owned().collect();
        let given = pairs
            .iter()
            .find(|(k, _)| k == "url")
            .map(|(_, v)| v.clone());
        if link.scheme() != "mesa"
            || link.host_str() != Some("clone")
            || !link.path().is_empty()
            || link.fragment().is_some_and(|f| !f.is_empty())
            || pairs.len() != 1
            || given.as_deref().unwrap_or_default().is_empty()
        {
            return Err("expected mesa://clone?url=<repository-url>");
        }
        source = given.unwrap_or_default();
    }
    let path = if let Some(rest) = scp_path(&source) {
        rest.to_owned()
    } else {
        let parsed =
            url::Url::parse(&source).map_err(|_| "expected an HTTPS or SSH repository URL")?;
        let scheme = parsed.scheme();
        let user = parsed.username();
        if !["https", "ssh"].contains(&scheme)
            || parsed.host_str().unwrap_or_default().is_empty()
            || parsed.password().is_some_and(|p| !p.is_empty())
            || parsed.query().is_some_and(|q| !q.is_empty())
            || parsed.fragment().is_some_and(|f| !f.is_empty())
            || (!user.is_empty() && !(scheme == "ssh" && user == "git"))
        {
            return Err("repository URL must be HTTPS or SSH without credentials or query");
        }
        decode_uri_component(parsed.path()).ok_or("repository URL has an invalid path")?
    };
    let repo = path.split('/').rfind(|p| !p.is_empty()).unwrap_or_default();
    let slug = crate::slug::slugify(repo.strip_suffix(".git").unwrap_or(repo));
    if slug.is_empty() {
        return Err("repository URL needs a project name");
    }
    Ok((source, slug))
}

/// `/^git@[A-Za-z0-9.-]+:[^\s]+$/`: the path after the colon of an scp-like SSH address.
fn scp_path(source: &str) -> Option<&str> {
    let (host, rest) = source.strip_prefix("git@")?.split_once(':')?;
    let host_ok = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    (host_ok && !rest.is_empty() && !rest.chars().any(is_js_space)).then_some(rest)
}

/// `decodeURIComponent`: each %XX a byte, the whole valid UTF-8; `None` where it throws.
fn decode_uri_component(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(
                u8::from_str_radix(hex, 16)
                    .ok()
                    .filter(|_| hex.bytes().all(|b| b.is_ascii_hexdigit()))?,
            );
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let (url, slug) = match repository_url(call.arg("url")) {
        Ok(found) => found,
        Err(message) => return Some(usage_error(json, message)),
    };
    // minimalProject's name check and a name YAML writes plain: past them, the original's.
    let plain = slug.starts_with(|c: char| c.is_ascii_lowercase())
        && !["true", "false", "null"].contains(&slug.as_str());
    if slug.len() > 252 || !plain {
        return None;
    }
    if let Err(code) = crate::config::loaded(call) {
        return Some(code);
    }
    let checkouts = crate::profile::path_of(call, "checkouts");
    let registry = crate::profile::path_of(call, "registry");
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&checkouts)
            .ok()?;
    }
    let path = format!("{checkouts}/{slug}");
    match std::fs::create_dir(&path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let message = format!("{path} already exists; choose a different repository");
            return Some(usage_error(json, &message));
        }
        Err(_) => return None,
    }
    let answered = clone_and_register(&url, &path, &registry, json);
    // cloneProject's finally: a clone not registered leaves nothing behind.
    if !matches!(answered, Some(Ok(_))) {
        let _ = std::fs::remove_dir_all(&path);
    }
    let (project, real, created) = match answered? {
        Ok(done) => done,
        Err(code) => return Some(code),
    };
    let mut data = project.clone();
    data["path"] = json!(real);
    data["created"] = json!(created);
    data["url"] = json!(url);
    data["receipt"] = Value::Null;
    let text = format!("cloned {} at {real}", project["name"].as_str()?);
    Some(say_data(json, &data, &text))
}

/// git clone, then `registerProject` with `create`: the project, its real path and whether
/// mesa.yaml was written; `Err` with core's answer.
fn clone_and_register(
    url: &str,
    path: &str,
    registry: &str,
    json: bool,
) -> Option<Result<(Value, String, bool), ExitCode>> {
    let failed = match crate::process::exec_at("git", &["clone", "--", url, path], 120, None, None)?
    {
        crate::process::Outcome::Done(_) => None,
        crate::process::Outcome::Missing(_) => {
            Some(("internal", "git not found on PATH".to_owned()))
        }
        crate::process::Outcome::TimedOut(_) => Some((
            "internal",
            "git clone timed out after two minutes".to_owned(),
        )),
        crate::process::Outcome::Failed(detail) => {
            Some(("usage", format!("git clone failed: {detail}")))
        }
    };
    if let Some((code, message)) = failed {
        return Some(Err(fail(json, code, &message)));
    }
    let real = std::fs::canonicalize(path).ok()?.to_str()?.to_owned();
    let created = !Path::new(&real).join("mesa.yaml").exists();
    let project = if created {
        let name = Path::new(&real).file_name()?.to_str()?;
        json!({"name": crate::slug::slugify(name), "priority": 0.5, "guardrail": "normal"})
    } else {
        match crate::projects::project_full(&real)? {
            Ok(project) => project,
            Err(failure) => return Some(Err(failure.answer(json))),
        }
    };
    let name = project["name"].as_str()?.to_owned();
    let changed = crate::projects::change_registry(Path::new(registry), |entries| {
        if let Some(clash) = entries
            .iter()
            .find(|e| e["name"] == name.as_str() || e["path"] == real.as_str())
        {
            let (n, p) = (clash["name"].as_str()?, clash["path"].as_str()?);
            let message = format!("already registered: {n} at {p}; run mesa unregister {n} first");
            return Some(Err(fail(json, "invalid_config", &message)));
        }
        if created {
            crate::projects::restore(&real, &name)?;
        }
        entries.push(json!({"name": name, "path": real}));
        Some(Ok(()))
    })?;
    Some(changed.map(|()| (project, real, created)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_repository_urls_as_core_does() {
        let ok = |u: &str| repository_url(u).map(|(_, slug)| slug);
        assert_eq!(
            ok("https://example.test/team/Tide_Tables.git").as_deref(),
            Ok("tide-tables")
        );
        assert_eq!(ok("git@example.test:team/x.git").as_deref(), Ok("x"));
        assert_eq!(
            ok("mesa://clone?url=ssh%3A%2F%2Fgit%40h%2Fa%2Fb").as_deref(),
            Ok("b")
        );
        assert!(ok("https://u:p@h/x").is_err() && ok("ssh://bob@h/x").is_err());
        assert_eq!(
            ok("https://h/%E0%A4%A"),
            Err("repository URL has an invalid path")
        );
        assert_eq!(ok("https://h/"), Err("repository URL needs a project name"));
    }
}
