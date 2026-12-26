//! A repository's settings on their way to a machine: without what signs in. They are read as git reads them;
//! what may still hold a sign-in stays, and is named.

use super::git_text::{Piece, Set, read, written};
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

/// Whether `text` may still hold a sign-in after `signed_out`: an address that is not as plain as it should be,
/// or the words that a password follows.
fn doubtful(text: &str) -> bool {
    const WORDS: [&str; 8] = [
        "token=",
        "token:",
        "pass:",
        "password=",
        "passwd=",
        "secret=",
        "authorization:",
        "bearer ",
    ];
    let lower = text.to_lowercase();
    // `name:password@host`, without a scheme.
    let bare = |word: &str| {
        let user = word.split_once('@').map(|(user, _)| user);
        !word.contains("://") && user.is_some_and(|user| user.contains(':'))
    };
    WORDS.iter().any(|word| lower.contains(word))
        || text.split_whitespace().any(bare)
        || doubtful_address(text)
}

/// `doubtful`, for the addresses in `text` alone.
fn doubtful_address(text: &str) -> bool {
    text.match_indices("://").any(|(at, _)| {
        let (before, after) = (&text[..at], &text[at + 3..]);
        if before.ends_with("file") {
            return false;
        }
        let word = after
            .split(['"', ' ', '\t', '\n'])
            .next()
            .unwrap_or_default();
        // The user of an SSH address is no secret.
        let user = word
            .split_once('@')
            .filter(|(user, _)| before.ends_with("ssh") && !user.contains([':', '/']));
        let rest = user.map_or(after, |(user, _)| &after[user.len() + 1..]);
        let word = user.map_or(word, |(_, rest)| rest);
        let host = word.split(['/', '?', '#']).next().unwrap_or_default();
        // An IPv6 address has colons of its own.
        let port = host.rsplit(']').next().and_then(|end| end.split_once(':'));
        word.contains('@')
            || rest.split('/').next().unwrap_or_default().contains('@')
            || port.is_some_and(|(_, port)| !port.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Why `text` does not cross.
pub(super) fn stays(text: &str) -> Option<String> {
    match patterns::secret_in(text.as_bytes()) {
        Some(kind) => Some(format!("{kind} is in it")),
        None => doubtful(text).then(|| "it may hold a sign-in".to_owned()),
    }
}

/// A repository's settings as they go to a machine.
#[derive(Default)]
pub(super) struct Settings {
    pub text: String,
    /// The hosts of its remotes.
    pub hosts: Vec<String>,
    /// The settings that stay for what may be in them, by name, each with why.
    pub stays: Vec<(String, String)>,
}

/// The settings in `text` without what signs in, their paths as the machine has them.
pub(super) fn config(text: &str, root: &Root) -> Settings {
    let (pieces, whole) = read(text);
    let mut out = Settings::default();
    // The section the settings are in: its name, how it is shown, and why it stays.
    let (mut section, mut shown, mut why) = (String::new(), String::new(), None);
    for piece in pieces {
        match piece {
            Piece::Section { name, sub, raw } => {
                let clean = sub.as_deref().map(signed_out);
                why = clean.as_deref().and_then(stays);
                shown = match &clean {
                    Some(clean) if why.is_none() => format!("{name}.{clean}"),
                    _ => name.clone(),
                };
                if why.is_none() && !name.starts_with("credential") {
                    out.text += &match &clean {
                        Some(clean)
                            if clean.contains(['"', '\\'])
                                || clean != sub.as_deref().unwrap_or_default() =>
                        {
                            let clean = clean.replace('\\', "\\\\").replace('"', "\\\"");
                            format!("[{name} \"{clean}\"]\n")
                        }
                        _ => format!("{raw}\n"),
                    };
                }
                section = name;
            }
            Piece::Set(set) => {
                let alias = section == "alias" || section.starts_with("alias.");
                // Whether the disk tells `A` from `a` is the machine's own.
                let disk = section == "core" && set.key == "ignorecase";
                if section.starts_with("credential") || disk || !alias && signs_in(&set.key) {
                    continue;
                }
                let why = why.clone().or_else(|| {
                    let value = set.value.as_deref().filter(|_| alias)?;
                    says_secret(value).then(|| "it may hold a sign-in".to_owned())
                });
                match why.map_or_else(|| setting(&set, root), Err) {
                    Ok((line, value)) => {
                        out.text += &line;
                        let remote = section == "remote" || section.starts_with("remote.");
                        if remote && set.key == "url" {
                            out.hosts.extend(host(&value).map(str::to_owned));
                        }
                    }
                    Err(why) => out.stays.push((format!("{shown}.{}", set.key), why)),
                }
            }
        }
    }
    if !whole {
        let why = "git does not read it from there on".to_owned();
        out.stays.push(("the rest".to_owned(), why));
    }
    out
}

/// Whether an alias may give a program a password or a token. In doubt it does.
fn says_secret(command: &str) -> bool {
    const WORDS: [&str; 7] = [
        "pass", "token", "secret", "api-key", "api_key", "apikey", "bearer",
    ];
    let lower = command.to_lowercase();
    // `curl -u name:password`, and not `push -u origin`.
    let user = |(at, flag): (usize, &str)| {
        let after = lower[at + flag.len()..].trim_start_matches([' ', '=', '"', '\'']);
        let word = after.split_whitespace().next().unwrap_or_default();
        word.contains(':')
    };
    WORDS.iter().any(|word| lower.contains(word))
        || signed_out(command) != command
        || lower.match_indices(" -u").any(user)
        || lower.match_indices(" --user").any(user)
}

/// Whether a setting of the name `key` holds a sign-in, or runs a program of this Mac to get one.
fn signs_in(key: &str) -> bool {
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
    KEYS.iter().any(|k| key.ends_with(k))
}

/// The line of `set` on the machine and its value there, or why it stays.
fn setting(set: &Set, root: &Root) -> Result<(String, String), String> {
    const NAMES: [&str; 5] = ["pass", "token", "secret", "apikey", "api-key"];
    if NAMES.iter().any(|name| set.key.contains(name)) {
        return Err("it may hold a sign-in".to_owned());
    }
    let Some(value) = &set.value else {
        return Ok((set.line(), String::new()));
    };
    let mut next = signed_out(value);
    // A proxy's address may have no scheme.
    if set.key.ends_with("proxy")
        && !next.contains("://")
        && let Some((_, host)) = next.rsplit_once('@')
    {
        next = host.to_owned();
    }
    if let Some(why) = stays(&next) {
        return Err(why);
    }
    let next = root.map.path(&next).unwrap_or(next);
    let line = match next == *value && !set.commented {
        true => set.line(),
        false => format!("\t{} = {}\n", set.key, written(&next)),
    };
    Ok((line, next))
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
        let Settings {
            text: next,
            hosts,
            stays,
        } = config(text, &root);
        assert_eq!(stays, []);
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
            "hookspath = /home/otter/hooks",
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

    #[test]
    fn an_address_that_is_not_plain_is_doubted() {
        for text in [
            "https://otter:pa/ss@code.example/x",
            "https://otter:pa ss@code.example/x",
            "https://otter:pa\"ss@code.example/x",
            "ssh://git:pa/ss@code.example/x",
            "otter:pass@code.example",
            "https://code.example/x?private_token=1",
            "!curl -H 'Authorization: Basic b3R0ZXI' x",
            "!curl -H 'PRIVATE-TOKEN: b3R0ZXI' x",
            "openssl enc -pass pass:b3R0ZXI",
        ] {
            assert!(doubtful(&signed_out(text)), "{text}");
        }
        for text in [
            "https://otter:pass@code.example/x",
            "ssh://git@code.example:22/x",
            "https://[::1]:8080/x",
            "git@code.example:tide/pool.git",
            "+refs/heads/*:refs/remotes/origin/*",
            "file:///srv/a@b/x",
            "otter@code.example",
        ] {
            assert!(!doubtful(&signed_out(text)), "{text}");
        }
    }
}
