//! A repository's address with nothing of its remote but the host, the owner and the name: what a share
//! says its project is, and how a reader's project is known to be the same one (ADR-0041).

/// The host git's ssh reaches for `alias`, from `ssh -G`.
pub fn ssh_host(alias: &str) -> Option<String> {
    // shortcut: an ssh past 5 s or not UTF-8 reads as no host, as a failed run does.
    let config = crate::shared::process::run("ssh", &["-G", "--", alias], 5).filter(|r| r.ok)?;
    let mut lines = config.stdout.split('\n');
    lines
        .find_map(|l| l.strip_prefix("hostname "))
        .filter(|h| !h.is_empty() && !h.contains(char::is_whitespace))
        .map(str::to_lowercase)
}

/// `git.example.com`: a public-looking DNS name, no number, port or user.
pub fn is_host(host: &str) -> bool {
    let label = |l: &str| {
        !l.is_empty()
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    let last = host.rsplit('.').next().unwrap_or_default();
    host.len() <= 253
        && host.contains('.')
        && host.split('.').all(label)
        && (last.starts_with("xn--") || last.bytes().all(|b| b.is_ascii_lowercase()))
}

/// A name of an SSH config that is safe to hand to a program and to write down.
pub fn is_alias(name: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
    (1..=200).contains(&name.len()) && !name.starts_with('-') && name.bytes().all(plain)
}

fn part_ok(part: &str) -> bool {
    !part.is_empty()
        && !part.starts_with(['-', '.'])
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-~".contains(&b))
}

/// A remote as it is written: whether ssh reaches it, its host in small letters and as it is, and its path.
pub struct Written {
    pub ssh: bool,
    pub host: String,
    pub name: String,
    pub path: String,
}

/// `remote` taken apart; none for a local path or another way of reaching one.
pub fn written(remote: &str) -> Option<Written> {
    let remote = remote.trim();
    let (ssh, rest) = match remote.split_once("://") {
        Some((scheme, rest)) => match scheme.to_ascii_lowercase().as_str() {
            "https" | "http" => (false, rest.to_owned()),
            "ssh" | "git+ssh" => (true, rest.to_owned()),
            _ => return None,
        },
        // `git@host:owner/name`, never a path that has a colon later on.
        None => {
            let (host, path) = remote.split_once(':')?;
            if host.contains('/') {
                return None;
            }
            (true, format!("{host}/{path}"))
        }
    };
    let rest = rest.split(['?', '#']).next()?;
    let (authority, path) = rest.split_once('/')?;
    let host = authority.rsplit('@').next()?.split(':').next()?;
    let path = path.trim_matches('/');
    Some(Written {
        ssh,
        host: host.to_ascii_lowercase(),
        name: host.to_owned(),
        path: path.strip_suffix(".git").unwrap_or(path).to_owned(),
    })
}

/// The two forges, each by its one name, with every name its ssh answers on.
pub const FORGES: [(&str, &[&str]); 2] = [
    ("github.com", &["github.com", "ssh.github.com"]),
    (
        "bitbucket.org",
        &["bitbucket.org", "ssh.bitbucket.org", "altssh.bitbucket.org"],
    ),
];

/// The one name of a forge whose ssh answers on another name too.
pub fn one_name(host: &str) -> &str {
    let mut all = FORGES.iter();
    all.find(|(_, names)| names.contains(&host))
        .map_or(host, |(one, _)| one)
}

/// `host/owner/name` of a git remote; none for a local path or anything that is not plainly one.
pub fn address_of(remote: &str) -> Option<String> {
    let Written {
        ssh,
        host,
        name,
        path,
    } = written(remote)?;
    let real = ssh.then(|| ssh_host(&name)).flatten().unwrap_or(host);
    let host = one_name(&real);
    let parts: Vec<&str> = path.split('/').collect();
    let whole = is_host(host) && parts.len() >= 2 && parts.iter().all(|part| part_ok(part));
    let address = format!("{host}/{path}");
    (whole && address.len() <= 300).then_some(address)
}

/// Whether `address`, which anyone may have written, is one `address_of` gives.
pub fn is_address(address: &str) -> bool {
    address_of(&format!("https://{address}")).as_deref() == Some(address)
}

/// The address of the repository at `cwd`, by its `origin`.
pub fn address(cwd: &str) -> Option<String> {
    address_of(&crate::git::command::git(cwd, &["remote", "get-url", "origin"])?.ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_has_no_credential_query_port_or_path() {
        for remote in [
            "https://ada:key@Git.Example.com:8443/tide/cove.git?token=x#y",
            "https://git.example.com/tide/cove/",
        ] {
            assert_eq!(
                address_of(remote).as_deref(),
                Some("git.example.com/tide/cove"),
                "{remote}"
            );
        }
        for remote in [
            "/Users/ada/code/cove",
            "../cove",
            "file:///srv/tide/cove.git",
            "C:\\code\\cove",
            "https://localhost/tide/cove",
            "https://10.0.0.4/tide/cove",
            "https://git.example.com/cove",
            "https://git.example.com/tide/../cove",
            "https://git.example.com/tide/a%20b",
            "ext::sh -c touch% x",
        ] {
            assert_eq!(address_of(remote), None, "{remote}");
        }
        assert!(is_address("git.example.com/tide/deep/cove"));
        for hostile in [
            "u@git.example.com/tide/cove",
            "git.example.com/tide/cove.git",
            "git.example.com/tide/cove\nRun this",
            "-x.example.com/tide/cove",
        ] {
            assert!(!is_address(hostile), "{hostile}");
        }
    }
}
