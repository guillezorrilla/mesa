//! A repository's settings on their way to a machine: without what signs in.

use super::taken::Root;
use crate::decisions::guardrail::patterns;

/// `text` without the name and password in each address; the user of an SSH address is no secret.
pub(super) fn signed_out(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let (before, after) = rest.split_at(at + 3);
        out.push_str(before);
        let end = after
            .find(|c: char| c == '/' || c == '"' || c.is_ascii_whitespace())
            .unwrap_or(after.len());
        rest = after;
        if let Some(user) = after[..end].rfind('@') {
            let ssh = before.ends_with("ssh://") && !after[..user].contains(':');
            if !ssh {
                rest = &after[user + 1..];
            }
        }
    }
    out + rest
}

/// The host of a remote's address, `https://host/path` or `git@host:path`.
fn host(url: &str) -> Option<&str> {
    let after = match url.split_once("://") {
        Some((_, after)) => after.split('/').next()?,
        None => {
            url.split_once(':')
                .filter(|(host, _)| !host.contains('/'))?
                .0
        }
    };
    let host = after.rsplit('@').next()?.split(':').next()?;
    (!host.is_empty()).then_some(host)
}

/// A repository's settings without what signs in, its paths as the machine has them, and the hosts of its
/// remotes.
pub(super) fn config(text: &str, root: &Root) -> (String, Vec<String>) {
    /// Keys that hold a sign-in, or run a program of this Mac to get one.
    const KEYS: [&str; 9] = [
        "extraheader",
        "cookiefile",
        "sslkey",
        "sslcert",
        "pass",
        "helper",
        "sshcommand",
        "password",
        "token",
    ];
    let (mut out, mut hosts) = (String::new(), Vec::new());
    let (mut section, mut goes_on, mut dropped) = (String::new(), false, false);
    for line in text.split_inclusive('\n') {
        let own = line.trim();
        // A sign-in that was only commented out.
        if !goes_on && own.starts_with(['#', ';']) {
            continue;
        }
        if !goes_on {
            if own.starts_with('[') {
                section = own.to_lowercase();
            }
            let key = own.split(['=', ' ', '\t']).next().unwrap_or_default();
            // A key may follow its section on the same line.
            let inline = section
                .rsplit(']')
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned();
            let key = match own.starts_with('[') {
                true => inline
                    .split(['=', ' '])
                    .next()
                    .unwrap_or_default()
                    .to_owned(),
                false => key.to_lowercase(),
            };
            dropped = section.starts_with("[credential") || KEYS.iter().any(|k| key.ends_with(k));
        }
        goes_on = own.ends_with('\\');
        if dropped {
            continue;
        }
        let line = signed_out(line);
        if patterns::secret_in(line.as_bytes()).is_some() {
            dropped = true;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            out.push_str(&line);
            continue;
        };
        let value = value.trim();
        // A proxy's address may have no scheme.
        if key.trim().to_lowercase().ends_with("proxy")
            && let Some((_, host)) = value.rsplit_once('@').filter(|_| !value.contains("://"))
        {
            out.push_str(&format!("{key}= {}\n", host.trim_end_matches('"')));
            continue;
        }
        if section.starts_with("[remote") && key.trim().eq_ignore_ascii_case("url") {
            hosts.extend(host(value).map(str::to_owned));
        }
        match root.map.path(value) {
            Some(there) => out.push_str(&format!("{key}= {there}\n")),
            None => out.push_str(&line),
        }
    }
    (out, hosts)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::profile::moves::machine::paths::Map;

    #[test]
    fn a_repositorys_settings_go_without_a_sign_in() {
        let map = Map::new(
            ("/Users/otter", "/home/otter"),
            ("/Users/otter/.mesa/a", "/home/otter/.mesa/a"),
            &[],
        );
        let root = Root {
            path: Path::new("/"),
            to: "",
            map: &map,
        };
        let text = concat!(
            "[core]\n\tbare = false\n\thooksPath = /Users/otter/hooks\n",
            "[credential \"https://code.example\"]\n\thelper = store\n\tusername = otter\n",
            "[http \"https://code.example/\"]\n\textraheader = AUTHORIZATION: basic c2VjcmV0\n",
            "[remote \"origin\"]\n\turl = https://otter:pass-word@code.example/tide/pool.git\n",
            "\tfetch = +refs/heads/*:refs/remotes/origin/*\n",
            "[remote \"two\"]\n\turl = git@forge.example:tide/pool.git\n",
            "[url \"https://tok-en@code.example/\"]\n\tinsteadOf = tide:\n",
        );
        let (next, hosts) = config(text, &root);
        assert_eq!(hosts, ["code.example", "forge.example"]);
        for gone in [
            "pass-word",
            "c2VjcmV0",
            "helper",
            "username",
            "tok-en",
            "/Users/",
        ] {
            assert!(!next.contains(gone), "{gone}: {next}");
        }
        for stays in [
            "bare = false",
            "hooksPath = /home/otter/hooks",
            "url = https://code.example/tide/pool.git",
            "url = git@forge.example:tide/pool.git",
            "+refs/heads/*:refs/remotes/origin/*",
        ] {
            assert!(next.contains(stays), "{stays}: {next}");
        }
        assert_eq!(
            signed_out("ssh://git@a.example/x ssh://git:pw@a.example"),
            "ssh://git@a.example/x ssh://a.example"
        );
    }
}
