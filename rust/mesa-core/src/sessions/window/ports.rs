//! `mesa ports [session]` (cli ports.ts over inspect.ts `ports`): the local URLs sessions' dev
//! servers printed in their windows (window/advertised-urls.ts `advertisedUrls`), each marked by
//! one lsof call (listening-ports.ts) whether it listens now, the listening ones first.

use std::collections::{BTreeMap, BTreeSet, HashSet};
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
    let found = advertised(call, &records);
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

/// The origins this checkout's live sessions printed for this machine and still serve.
pub(crate) fn serving(call: &Call, checkout: &Value) -> Vec<String> {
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
    let origins: BTreeSet<String> = advertised(call, &records)
        .iter()
        .filter(|u| u["listening"] == true)
        .filter(|u| u["host"].as_str().is_some_and(|h| LOOPBACK.contains(&h)))
        .filter_map(|u| {
            let url = u["url"].as_str()?;
            let host = url.find("://")? + 3;
            let end = url[host..].find('/').map_or(url.len(), |n| host + n);
            Some(url[..end].to_owned())
        })
        .collect();
    origins.into_iter().collect()
}

/// The local URLs these sessions printed, the ones that listen now first.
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
    if !found.is_empty() {
        let listening = listening_ports();
        for url in &mut found {
            let port = url["port"].as_u64().unwrap_or_default() as u16;
            url["listening"] = listening
                .as_ref()
                .map_or(Value::Null, |l| json!(l.contains(&port)));
        }
        // A stable sort, listening first.
        found.sort_by_key(|u| u["listening"] != true);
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
/// `None` when lsof is missing, times out or fails with output (an exit 1 with none is no port).
fn listening_ports() -> Option<HashSet<u16>> {
    let ran = crate::shared::process::run("lsof", &["-nP", "-iTCP", "-sTCP:LISTEN", "-Fpn"], 5)?;
    if !ran.ok {
        return (ran.stdout.is_empty() && ran.stderr.is_empty()).then(HashSet::new);
    }
    Some(
        ran.stdout
            .lines()
            .filter_map(|l| l.strip_prefix('n'))
            .filter_map(|n| n.rsplit(':').next()?.parse::<u16>().ok())
            .collect(),
    )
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
