//! `mesa ports [session]` (cli ports.ts over inspect.ts `ports`): the local URLs sessions' dev
//! servers printed in their windows (window/advertised-urls.ts `advertisedUrls`), each marked by
//! one lsof call (listening-ports.ts) whether it listens now, the listening ones first.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;

/// How far back in each Output log Mesa looks.
const LOG_LINES: usize = 2000;
const LOOPBACK: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];
const ANY: [&str; 2] = ["0.0.0.0", "[::]"];

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let sessions = crate::profile::context::path_of(call, "sessions");
    let records = match call.one("session") {
        Some(id) => match crate::sessions::record::store::record(Path::new(&sessions), id) {
            Ok(record) => vec![record],
            Err(failure) => return Some(failure.answer(json)),
        },
        None => match crate::sessions::record::store::listed(Path::new(&sessions)) {
            Ok(all) => all
                .into_iter()
                .filter(|r| r.get("endedAt").is_none_or(Value::is_null))
                .collect(),
            Err(failure) => return Some(failure.answer(json)),
        },
    };
    let mut found = advertised(call, &records);
    if !found.is_empty() {
        let listening = listening_ports();
        for url in &mut found {
            let port = url["port"].as_u64().unwrap_or_default() as u16;
            url["listening"] = listening
                .as_ref()
                .map_or(Value::Null, |l| json!(l.contains_key(&port)));
        }
        // A stable sort, listening first.
        found.sort_by_key(|u| u["listening"] != true);
    }

    let text = found
        .iter()
        .map(|u| {
            let state = match u["listening"].as_bool() {
                None => "unknown",
                Some(true) => "listening",
                Some(false) => "closed",
            };
            let s = |k: &str| u[k].as_str().unwrap_or_default().to_owned();
            format!(
                "{}  {state}  {} {}",
                s("url"),
                s("session"),
                s("sessionName")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let text = if text.is_empty() {
        "no session printed a local URL".to_owned()
    } else {
        text
    };
    Some(say_data(json, &json!({"ports": found}), &text))
}

#[derive(Default)]
pub(crate) struct Serving {
    pub origins: Vec<String>,
    pub declared_unverified: bool,
}

/// Only the checkout's own listeners can confirm a printed URL or occupy a declared fallback safely.
pub(crate) fn serving(call: &Call, checkout: &Value, declared: Option<u16>) -> Serving {
    let sessions = crate::profile::context::path_of(call, "sessions");
    let here = |record: &Map<String, Value>| {
        let folder = record
            .get("cwd")
            .and_then(Value::as_str)
            .or_else(|| record.get("worktree")?["path"].as_str());
        record.get("endedAt").is_none_or(Value::is_null)
            && record.get("project") == checkout.get("project")
            && match folder {
                Some(folder) => std::fs::canonicalize(folder)
                    .is_ok_and(|path| path.to_str() == checkout["path"].as_str()),
                None => checkout["registered"] == true,
            }
    };
    let records: Vec<_> = crate::sessions::record::store::readable(Path::new(&sessions))
        .unwrap_or_default()
        .into_iter()
        .filter(here)
        .collect();
    let Some(root) = checkout["path"].as_str() else {
        return Serving::default();
    };
    let found = advertised(call, &records);
    let port = |u: &Value| u["port"].as_u64().unwrap_or_default() as u16;
    let wanted: BTreeSet<_> = found.iter().map(port).chain(declared).collect();
    if wanted.is_empty() {
        return Serving::default();
    }
    let Some(mut ports) = listening_ports() else {
        return Serving {
            origins: vec![],
            declared_unverified: declared.is_some(),
        };
    };
    ports.retain(|number, _| wanted.contains(number));
    let here = local_pids(Path::new(root), &ports).unwrap_or_default();
    let occupied = declared.filter(|p| ports.contains_key(p));
    ports.retain(|_, owners| owners.is_subset(&here));
    let declared_unverified = occupied.is_some_and(|p| !ports.contains_key(&p));
    let origins: BTreeSet<String> = found
        .iter()
        .filter(|u| ports.contains_key(&port(u)))
        .filter(|u| u["host"].as_str().is_some_and(|h| LOOPBACK.contains(&h)))
        .filter_map(|u| {
            let url = u["url"].as_str()?;
            let host = url.find("://")? + 3;
            let end = url[host..].find('/').map_or(url.len(), |n| host + n);
            Some(url[..end].to_owned())
        })
        .collect();
    Serving {
        origins: origins.into_iter().collect(),
        declared_unverified,
    }
}

/// The local URLs these sessions printed.
fn advertised(call: &Call, records: &[Map<String, Value>]) -> Vec<Value> {
    let logs = crate::profile::context::path_of(call, "logs");
    let mut found: Vec<Value> = Vec::new();
    for record in records {
        let id = record["id"].as_str().unwrap_or_default();
        let lines = crate::agents::reading::run_result::output_tail(&logs, id, Some(LOG_LINES))
            .unwrap_or_default();
        let name = crate::sessions::record::store::title(&Value::Object(record.clone()), id);
        for (url, host, port) in advertised_in(&lines) {
            found.push(
                json!({"session": id, "sessionName": name, "url": url, "host": host, "port": port}),
            );
        }
    }
    found
}

/// `isLocal`: this machine or a private IPv4 address (10/8, 172.16/12, 192.168/16).
fn is_local(host: &str) -> bool {
    if LOOPBACK.contains(&host) || ANY.contains(&host) {
        return true;
    }
    let octets: Vec<Option<u8>> = host
        .split('.')
        .map(|o| {
            o.parse::<u8>()
                .ok()
                .filter(|_| !o.is_empty() && o.bytes().all(|b| b.is_ascii_digit()))
        })
        .collect();
    match octets.as_slice() {
        [Some(a), Some(b), Some(_), Some(_)] => {
            *a == 10 || (*a == 172 && (16..=31).contains(b)) || (*a == 192 && *b == 168)
        }
        _ => false,
    }
}

/// `advertisedIn`: the local URLs with a port in `lines`, the newest line's per port, in port
/// order, except that a LAN address never replaces this machine's for the same port.
fn advertised_in(lines: &[String]) -> Vec<(String, String, u16)> {
    let mut by_port: BTreeMap<u16, (String, String)> = BTreeMap::new();
    for line in lines {
        for m in urls(line) {
            let Ok(port) = m.port.parse::<u32>() else {
                continue;
            };
            let lower = m.host.to_lowercase();
            let host = if ANY.contains(&lower.as_str()) {
                "localhost".to_owned()
            } else {
                lower.clone()
            };
            if !is_local(&lower) || !(1..=65535).contains(&port) {
                continue;
            }
            let port = port as u16;
            if let Some((_, kept)) = by_port.get(&port)
                && LOOPBACK.contains(&kept.as_str())
                && !LOOPBACK.contains(&host.as_str())
            {
                continue;
            }
            let path = m
                .path
                .trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']']);
            let path = if path.is_empty() { "/" } else { path };
            by_port.insert(port, (format!("{}://{host}:{port}{path}", m.scheme), host));
        }
    }
    by_port
        .into_iter()
        .map(|(port, (url, host))| (url, host, port))
        .collect()
}

/// One URL_PATTERN match: `\b(https?)://(\[[0-9a-fA-F:]+\]|[A-Za-z0-9.-]+):(\d{1,5})(?!\d)(/[^\s'"<>\`]*)?`.
struct Url<'a> {
    scheme: &'a str,
    host: &'a str,
    port: &'a str,
    path: &'a str,
}

/// Every URL_PATTERN match in `line`, as matchAll finds them left to right.
fn urls(line: &str) -> Vec<Url<'_>> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let run = |s: &str, ok: &dyn Fn(char) -> bool| s.find(|c: char| !ok(c)).unwrap_or(s.len());
    let mut out = Vec::new();
    let mut at = 0;
    while at < line.len() {
        let rest = &line[at..];
        let step = rest.chars().next().map_or(1, char::len_utf8);
        let bounded = !line[..at].chars().next_back().is_some_and(word);
        let scheme = ["https", "http"]
            .into_iter()
            .find(|s| rest.starts_with(&format!("{s}://")));
        let found = scheme.filter(|_| bounded).and_then(|scheme| {
            let after = &rest[scheme.len() + 3..];
            let host_len = if let Some(bracketed) = after.strip_prefix('[') {
                let inner = run(bracketed, &|c| c.is_ascii_hexdigit() || c == ':');
                (inner > 0 && bracketed[inner..].starts_with(']')).then_some(inner + 2)?
            } else {
                Some(run(after, &|c| {
                    c.is_ascii_alphanumeric() || c == '.' || c == '-'
                }))
                .filter(|n| *n > 0)?
            };
            let host = &after[..host_len];
            let digits_at = after[host_len..].strip_prefix(':')?;
            let digits = run(digits_at, &|c| c.is_ascii_digit());
            if digits == 0 || digits > 5 {
                return None;
            }
            let port = &digits_at[..digits];
            let tail = &digits_at[digits..];
            let path = if let Some(rest) = tail.strip_prefix('/') {
                let n = 1 + run(rest, &|c| !c.is_whitespace() && !"'\"<>`".contains(c));
                &tail[..n]
            } else {
                ""
            };
            let len = scheme.len() + 3 + host_len + 1 + digits + path.len();
            Some((
                Url {
                    scheme,
                    host,
                    port,
                    path,
                },
                len,
            ))
        });
        match found {
            Some((url, len)) => {
                out.push(url);
                at += len;
            }
            None => at += step,
        }
    }
    out
}

/// listening-ports.ts `listeningPorts`: the TCP ports this machine listens on, from one lsof;
/// Only a silent exit 1 means no listeners. Other failures leave ownership unknown.
fn listening_ports() -> Option<BTreeMap<u16, BTreeSet<u32>>> {
    let ran = crate::shared::process::run("lsof", &["-nP", "-iTCP", "-sTCP:LISTEN", "-Fpn"], 5)?;
    if !ran.ok {
        return (ran.code == Some(1) && ran.stdout.is_empty() && ran.stderr.is_empty())
            .then(BTreeMap::new);
    }
    let mut ports = BTreeMap::<u16, BTreeSet<u32>>::new();
    for (pid, name) in names(&ran.stdout) {
        if let Some(port) = name.rsplit(':').next().and_then(|n| n.parse().ok()) {
            ports.entry(port).or_default().insert(pid);
        }
    }
    Some(ports)
}

fn local_pids(root: &Path, ports: &BTreeMap<u16, BTreeSet<u32>>) -> Option<BTreeSet<u32>> {
    // A log may outlive a server. Require every listener on the port to belong here.
    let pids: BTreeSet<_> = ports.values().flatten().filter(|&&pid| pid != 0).collect();
    if pids.is_empty() {
        return Some(BTreeSet::new());
    }
    let list = pids
        .into_iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let dirs = crate::shared::process::run("lsof", &["-a", "-p", &list, "-d", "cwd", "-Fpn"], 5)?;
    if !dirs.ok {
        return None;
    }
    let here: BTreeSet<_> = names(&dirs.stdout)
        .filter(|(pid, path)| {
            *pid != 0 && std::fs::canonicalize(path).is_ok_and(|cwd| belongs_to(root, &cwd))
        })
        .map(|(pid, _)| pid)
        .collect();
    Some(here)
}

// A nested repository or linked worktree owns its listeners, even inside a project folder.
fn belongs_to(root: &Path, cwd: &Path) -> bool {
    cwd.starts_with(root)
        && cwd
            .ancestors()
            .take_while(|dir| *dir != root)
            .all(|dir| matches!(dir.join(".git").try_exists(), Ok(false)))
}

fn names(output: &str) -> impl Iterator<Item = (u32, &str)> {
    let mut pid = 0;
    output.lines().filter_map(move |line| {
        if let Some(id) = line.strip_prefix('p') {
            pid = id.parse().unwrap_or_default();
        }
        Some((pid, line.strip_prefix('n')?))
    })
}

#[cfg(test)]
mod tests {
    use super::advertised_in;

    #[test]
    fn local_urls_by_port_and_the_machine_first() {
        let lines: Vec<String> = [
            "  Local:   http://localhost:5173/",
            "  Network: http://192.168.1.4:5173/",
            "listening on http://0.0.0.0:3000/api).",
            "see https://example.com:443/ and http://8.8.8.8:80",
            "http://127.0.0.1:1234567",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let found = advertised_in(&lines);
        assert_eq!(
            found,
            vec![
                (
                    "http://localhost:3000/api".to_owned(),
                    "localhost".to_owned(),
                    3000
                ),
                (
                    "http://localhost:5173/".to_owned(),
                    "localhost".to_owned(),
                    5173
                ),
            ]
        );
    }
}
