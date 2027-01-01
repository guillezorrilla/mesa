//! The registered project and number a pull request's URL names, on GitHub or Bitbucket.

use std::process::ExitCode;

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, usage_error};
use crate::prs::reach::projects::providers;

/// The provider, `owner/repo` and number a pull request's `url` names: WHATWG's parse (the url
/// crate), a host that is one of the two, and a path `pull_link` reads.
pub(crate) fn of_url(url: &str) -> Option<(&'static str, String, f64)> {
    let parsed = url::Url::parse(crate::shared::formats::schema::js_trim(url)).ok()?;
    let (provider, word) = match parsed.host_str()? {
        "github.com" => ("github", "pull"),
        "bitbucket.org" => ("bitbucket", "pull-requests"),
        _ => return None,
    };
    let (owner, repo, number) = pull_link(parsed.path(), word)?;
    Some((provider, format!("{owner}/{repo}"), number))
}

/// `targetOf` a URL: what `of_url` reads, then the project whose origin is its repo.
pub(in crate::prs) fn url_target(call: &Call, url: &str) -> Result<(String, f64), ExitCode> {
    let Some((provider, repo, number)) = of_url(url) else {
        let message = format!("{url} is not a pull request URL of GitHub or Bitbucket");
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
    let wanted = repo.to_lowercase();
    let project = rows.iter().find(
        |(_, f, _)| matches!(f, Some((p, r)) if *p == provider && r.to_lowercase() == wanted),
    );
    match project {
        Some((name, ..)) => Ok((name.clone(), number)),
        None => Err(fail(
            call.json,
            "not_found",
            &format!("no registered project is {repo}"),
        )),
    }
}

/// `^/(OWNER)/(REPO)/<word>/(\d+)/?$` on a pathname; the number as `Number` reads it.
fn pull_link<'a>(path: &'a str, word: &str) -> Option<(&'a str, &'a str, f64)> {
    let path = path.strip_prefix('/')?;
    let path = path.strip_suffix('/').unwrap_or(path);
    let [owner, repo, at, number] = path.split('/').collect::<Vec<_>>()[..] else {
        return None;
    };
    let b = owner.as_bytes();
    let owner_ok = !b.is_empty()
        && b.iter()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(c))
        && b[0] != b'-'
        && b[b.len() - 1] != b'-';
    let repo_ok = !repo.is_empty()
        && repo
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
    let digits = !number.is_empty() && number.bytes().all(|c| c.is_ascii_digit());
    (at == word && owner_ok && repo_ok && digits)
        .then(|| (owner, repo, number.parse().unwrap_or(f64::INFINITY)))
}
