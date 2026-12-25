//! The registered project and number a GitHub pull request's URL names.

use std::process::ExitCode;

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, usage_error};
use crate::prs::reach::projects::providers;

/// `targetOf` a URL: WHATWG's parse (the url crate), a github.com host, and a path
/// `githubPullLink` reads (PULL_PATH); then the project whose origin is its repo.
pub(in crate::prs) fn url_target(call: &Call, url: &str) -> Result<(String, f64), ExitCode> {
    let parsed = url::Url::parse(crate::shared::formats::schema::js_trim(url)).ok();
    let link = parsed
        .as_ref()
        .filter(|u| u.host_str() == Some("github.com"))
        .and_then(|u| pull_link(u.path()));
    let Some((owner, repo, number)) = link else {
        let message = format!("{url} is not a GitHub pull request URL");
        return Err(usage_error(call.json, &message));
    };
    let rows = providers(call, None)?;
    // projectOf runs core's projects(), which probes each provider's CLI.
    let mut probed: Vec<&str> = Vec::new();
    for (_, found, _) in &rows {
        if let Some((p, _)) = found
            && !probed.contains(p)
        {
            // The probe's own outcome does not change which project is named.
            let _ = crate::prs::reach::provider::state_of(p);
            probed.push(p);
        }
    }
    let wanted = format!("{owner}/{repo}").to_lowercase();
    let project = rows
        .iter()
        .find(|(_, f, _)| f.as_ref().is_some_and(|(_, r)| r.to_lowercase() == wanted));
    match project {
        Some((name, ..)) => Ok((name.clone(), number)),
        None => Err(fail(
            call.json,
            "not_found",
            &format!("no registered project is {owner}/{repo}"),
        )),
    }
}

/// PULL_PATH: `^/(OWNER)/(REPO)/pull/(\d+)/?$` on a pathname; the number as `Number` reads it.
fn pull_link(path: &str) -> Option<(&str, &str, f64)> {
    let path = path.strip_prefix('/')?;
    let path = path.strip_suffix('/').unwrap_or(path);
    let [owner, repo, "pull", number] = path.split('/').collect::<Vec<_>>()[..] else {
        return None;
    };
    let b = owner.as_bytes();
    let owner_ok = !b.is_empty()
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-')
        && b[0] != b'-'
        && b[b.len() - 1] != b'-';
    let repo_ok = !repo.is_empty()
        && repo
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
    let digits = !number.is_empty() && number.bytes().all(|c| c.is_ascii_digit());
    (owner_ok && repo_ok && digits).then(|| (owner, repo, number.parse().unwrap_or(f64::INFINITY)))
}
