//! What a workspace keeps between sends: cookies a server set, and where a site's certificates are.
//! Sealed in one file per profile. A listing names a cookie and never shows its value.
use super::sealed::Use;
use crate::api::{Response, SendInput, model, transport};
use crate::cli::output::Failure;
use crate::shared::state::{Change, change_json, now_ms, read_json};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use transport::{Connection, certificate_path, path_matches};
use url::Url;

pub(in crate::api) const MOST: usize = 128;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::api) struct Kept {
    /// The one host that set it. A wider Domain is not followed, so no other site gets it.
    host: String,
    key: String,
    value: String,
    path: String,
    secure: bool,
    /// None ends with the jar being cleared.
    expires: Option<i64>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Certificates {
    private_ca: Option<String>,
    client_cert: Option<String>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Jar {
    #[serde(default)]
    cookies: Vec<Kept>,
    /// By origin. Paths only, the files stay where they are.
    #[serde(default)]
    certificates: BTreeMap<String, Certificates>,
}

type Jars = BTreeMap<String, Jar>;

/// The jars of one profile, on disk.
pub(in crate::api) struct Store {
    pub file: PathBuf,
    pub profile: String,
}

fn decode(profile: &str, stored: Option<&Value>) -> Result<Jars, Failure> {
    match stored.map(|v| v["sealed"].as_str()) {
        None => Ok(Jars::default()),
        Some(Some(sealed)) => Use::Jar.open(profile, b"jar", sealed),
        Some(None) => Err(Failure::new(
            "invalid_config",
            "Cannot read the kept cookies.",
        )),
    }
}

fn read(store: &Store) -> Result<Jars, Failure> {
    let stored = read_json(&store.file)
        .ok_or_else(|| Failure::new("invalid_config", "Cannot read the kept cookies."))?;
    decode(&store.profile, stored.as_ref())
}

fn change(
    store: &Store,
    workspace: &str,
    act: impl FnOnce(&mut Jar) -> Result<(), Failure>,
) -> Result<Jars, Failure> {
    let profile = store.profile.as_str();
    change_json(&store.file, |stored| {
        let next = decode(profile, stored).and_then(|mut jars| {
            act(jars.entry(workspace.into()).or_default())?;
            jars.retain(|_, jar| !jar.cookies.is_empty() || !jar.certificates.is_empty());
            let bytes = serde_json::to_vec(&jars)
                .map_err(|_| Failure::internal("Cannot keep these cookies."))?;
            Ok((
                json!({"sealed":Use::Jar.seal(profile, b"jar", bytes)?}),
                jars,
            ))
        });
        match next {
            Ok((stored, jars)) => Change::Next(stored, jars),
            Err(error) => Change::Fail(error),
        }
    })
    .ok_or_else(|| Failure::internal("Cannot update the kept cookies. Retry."))?
}

/// `Wed, 21 Oct 2026 07:28:00 GMT`, in either separator servers use.
fn http_date(text: &str) -> Option<i64> {
    let words: Vec<&str> = text
        .split([' ', '-'])
        .filter(|word| !word.is_empty())
        .collect();
    let [_, day, month, year, time, ..] = words[..] else {
        return None;
    };
    const MONTHS: &str = "JanFebMarAprMayJunJulAugSepOctNovDec";
    let month = MONTHS.find(month.get(..3)?)? as i64 / 3 + 1;
    let year: i64 = year.parse().ok()?;
    let year = match year {
        0..70 => year + 2000,
        70..100 => year + 1900,
        _ => year,
    };
    let mut clock = time.split(':').map(str::parse::<i64>);
    let mut part = || clock.next()?.ok();
    let seconds = part()? * 3600 + part()? * 60 + part()?;
    // Days since 1970-03-01 in years that start in March, so a leap day comes last.
    let (y, m) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = y * 365 + y.div_euclid(4) - y.div_euclid(100)
        + y.div_euclid(400)
        + (153 * m + 2) / 5
        + day.parse::<i64>().ok()?
        - 719_469;
    Some((days * 86_400 + seconds) * 1000)
}

/// One Set-Cookie line, as RFC 6265 reads it.
fn parsed(line: &str, url: &Url) -> Option<Kept> {
    let mut parts = line.split(';').map(str::trim);
    let (key, value) = parts.next()?.split_once('=')?;
    let directory = url.path().rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut kept = Kept {
        host: url.host_str()?.to_owned(),
        key: key.trim().to_owned(),
        value: value.trim().to_owned(),
        path: if directory.is_empty() { "/" } else { directory }.to_owned(),
        secure: false,
        expires: None,
    };
    let mut age = None;
    for part in parts {
        let (name, value) = part.split_once('=').unwrap_or((part, ""));
        match name.to_ascii_lowercase().as_str() {
            "path" if value.starts_with('/') => kept.path = value.to_owned(),
            "secure" => kept.secure = true,
            "max-age" => age = value.parse::<i64>().ok(),
            "expires" => kept.expires = http_date(value),
            _ => {}
        }
    }
    if let Some(seconds) = age {
        kept.expires = Some(now_ms().saturating_add(seconds.saturating_mul(1000)));
    }
    (model::token(&kept.key)
        && !kept.value.chars().any(char::is_control)
        && !(kept.secure && url.scheme() != "https"))
        .then_some(kept)
}

fn read_lines(set: &[(Url, String)]) -> Vec<Kept> {
    set.iter()
        .filter_map(|(url, line)| parsed(line, url))
        .collect()
}

fn put(cookies: &mut Vec<Kept>, set: Vec<Kept>) {
    for cookie in set {
        cookies.retain(|c| (&c.host, &c.key, &c.path) != (&cookie.host, &cookie.key, &cookie.path));
        cookies.push(cookie);
    }
    let now = now_ms();
    cookies.retain(|c| c.expires.is_none_or(|at| at > now));
}

/// Add what a response set to the cookies a run holds in memory.
pub(in crate::api) fn gather(cookies: &mut Vec<Kept>, response: &Response) {
    if let Some(exchange) = &response.exchange {
        put(cookies, read_lines(&exchange.set_cookies));
    }
}

/// Add what this workspace keeps for the request's origin. What the send supplies itself wins.
pub(in crate::api) fn fill(
    store: &Store,
    workspace: &str,
    send: &mut SendInput,
) -> Result<(), Failure> {
    let mut variables = send.variables.clone();
    variables.extend_from_slice(&send.once);
    let Ok(url) = transport::address(&send.request, &variables) else {
        // The send itself says what is wrong with its address.
        return Ok(());
    };
    let jars = match read(store) {
        // Without the certificate it needs, the connection itself fails.
        Err(_) if !send.request.settings.cookies => return Ok(()),
        jars => jars?,
    };
    let Some(jar) = { jars }.remove(workspace) else {
        return Ok(());
    };
    if let Some(kept) = jar.certificates.get(&url.origin().ascii_serialization()) {
        send.connection
            .certificates(kept.private_ca.as_ref(), kept.client_cert.as_ref());
    }
    if send.request.settings.cookies {
        send.connection.kept = jar.cookies;
    }
    Ok(())
}

/// The cookies one request of an exchange carries: what the send supplies, then what is kept, both
/// as the server has changed them on the way. Kept ones that do not fit stay out.
pub(in crate::api) fn carried(
    connection: &Connection,
    set: &[(Url, String)],
    url: &Url,
) -> Vec<(String, String)> {
    let set = read_lines(set);
    let here = |c: &Kept| path_matches(&c.path, url.path());
    let mut found: Vec<(String, String)> = connection
        .cookies_for(url.path())
        .filter(|row| !set.iter().any(|c| c.key == row.key && here(c)))
        .map(|row| (row.key.clone(), row.value.clone()))
        .collect();
    let mut kept = connection.kept.clone();
    put(&mut kept, set);
    kept.retain(|c| {
        Some(c.host.as_str()) == url.host_str() && (!c.secure || url.scheme() == "https") && here(c)
    });
    // The closest path wins, then the newest.
    kept.reverse();
    kept.sort_by_key(|c| std::cmp::Reverse(c.path.len()));
    let mut size: usize = found
        .iter()
        .map(|(key, value)| key.len() + value.len())
        .sum();
    for c in kept {
        let next = size + c.key.len() + c.value.len();
        if next <= 8192 && found.len() < MOST && !found.iter().any(|(key, _)| *key == c.key) {
            size = next;
            found.push((c.key, c.value));
        }
    }
    found
}

/// Keep what the server set on the way.
pub(in crate::api) fn keep(
    store: &Store,
    workspace: &str,
    response: &Response,
) -> Result<(), Failure> {
    let Some(exchange) = &response.exchange else {
        return Ok(());
    };
    let set = read_lines(&exchange.set_cookies);
    if set.is_empty() {
        return Ok(());
    }
    change(store, workspace, |jar| {
        put(&mut jar.cookies, set);
        // The oldest go first, as in a browser.
        let extra = jar.cookies.len().saturating_sub(MOST);
        jar.cookies.drain(..extra);
        Ok(())
    })
    .map(|_| ())
}

// serde cannot refuse unknown fields beside a flattened one.
#[derive(Deserialize)]
struct Input {
    workspace: String,
    #[serde(flatten)]
    action: Action,
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum Action {
    List,
    RemoveCookie {
        host: String,
        path: String,
        key: String,
    },
    ClearCookies,
    /// Without a path the origin's certificates are forgotten.
    SetCertificates {
        origin: String,
        private_ca: Option<String>,
        client_cert: Option<String>,
    },
}

pub(in crate::api) fn command(store: &Store, source: &str) -> Result<(Value, String), Failure> {
    const INVALID: &str = "Pipe a workspace and an action (list, removeCookie, clearCookies or setCertificates) as JSON on stdin.";
    let Input { workspace, action } =
        serde_json::from_str(source).map_err(|_| Failure::usage(INVALID))?;
    let mut jars = match action {
        Action::List => read(store)?,
        Action::RemoveCookie { host, path, key } => change(store, &workspace, |jar| {
            jar.cookies
                .retain(|c| (&c.host, &c.path, &c.key) != (&host, &path, &key));
            Ok(())
        })?,
        // A secret store that answers and still cannot open the file never will.
        Action::ClearCookies if read(store).is_err() => {
            Use::Jar.seal(&store.profile, b"jar", vec![])?;
            std::fs::remove_file(&store.file)
                .map_err(|_| Failure::internal("Cannot remove the kept cookies. Retry."))?;
            Jars::default()
        }
        Action::ClearCookies => change(store, &workspace, |jar| {
            jar.cookies.clear();
            Ok(())
        })?,
        Action::SetCertificates {
            origin,
            private_ca,
            client_cert,
        } => {
            let site = Url::parse(&origin)
                .ok()
                .filter(|url| url.scheme() == "https" && url.host_str().is_some())
                .ok_or_else(|| Failure::usage("Use an HTTPS origin such as https://api.example."))?
                .origin()
                .ascii_serialization();
            for path in [&private_ca, &client_cert].into_iter().flatten() {
                certificate_path(path).map_err(Failure::usage)?;
                if !std::path::Path::new(path).is_file() {
                    return Err(Failure::usage("Cannot find this certificate file."));
                }
            }
            change(store, &workspace, |jar| {
                if private_ca.is_none() && client_cert.is_none() {
                    jar.certificates.remove(&site);
                    return Ok(());
                }
                if jar.certificates.len() >= MOST {
                    return Err(Failure::usage("Keep certificates for up to 128 origins."));
                }
                let kept = Certificates {
                    private_ca,
                    client_cert,
                };
                jar.certificates.insert(site, kept);
                Ok(())
            })?
        }
    };
    let jar = jars.remove(&workspace).unwrap_or_default();
    let cookies: Vec<Value> = jar
        .cookies
        .iter()
        .map(|c| {
            json!({"host":c.host,"path":c.path,"key":c.key,"secure":c.secure,"expires":c.expires})
        })
        .collect();
    let certificates: Vec<Value> = jar
        .certificates
        .iter()
        .map(|(origin, kept)| {
            json!({"origin":origin,"privateCa":kept.private_ca,"clientCert":kept.client_cert})
        })
        .collect();
    let text = format!(
        "{} cookies and certificates for {} origins. Values are never shown.",
        cookies.len(),
        certificates.len()
    );
    Ok((json!({"cookies":cookies,"certificates":certificates}), text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_cookie_line_keeps_only_what_its_host_may_set() {
        let url = Url::parse("https://shop.example/api/login").unwrap();
        let kept = parsed(
            "sid=a=b; Domain=example; Max-Age=60; Expires=Wed, 21 Oct 2015 07:28:00 GMT",
            &url,
        )
        .unwrap();
        assert_eq!((kept.value.as_str(), kept.path.as_str()), ("a=b", "/api"));
        assert_eq!(kept.host, "shop.example");
        assert!(kept.expires.is_some_and(|at| at > now_ms()));
        assert_eq!(
            http_date("Wed, 21 Oct 2015 07:28:00 GMT"),
            Some(1_445_412_480_000)
        );
        assert_eq!(
            http_date("Thu, 29-Feb-24 00:00:00 GMT"),
            Some(1_709_164_800_000)
        );
        // Two digits from 70 are the last century, as a sign-out writes them.
        assert_eq!(http_date("Thu, 01-Jan-70 00:00:01 GMT"), Some(1000));
        let plain = Url::parse("http://shop.example/").unwrap();
        assert!(parsed("sid=1; Secure", &plain).is_none());
        assert!(parsed("no value", &url).is_none());
    }

    #[test]
    fn a_request_carries_the_closest_cookie_that_still_stands() {
        let at = |path: &str| Url::parse(&format!("https://shop.example{path}")).unwrap();
        let mut connection = Connection::default();
        let big = "x".repeat(5000);
        let lines = [
            "sid=admin; Path=/admin".to_owned(),
            "sid=all; Path=/".to_owned(),
            format!("one={big}; Path=/"),
            format!("two={big}; Path=/"),
        ];
        put(
            &mut connection.kept,
            lines
                .iter()
                .filter_map(|line| parsed(line, &at("/")))
                .collect(),
        );
        let sid = |set: &[(Url, String)], path: &str| {
            let found = carried(&connection, set, &at(path));
            let sid = found.iter().find(|(key, _)| key == "sid");
            (sid.map(|(_, value)| value.clone()), found.len())
        };
        // Both big ones are too much for one request.
        assert_eq!(sid(&[], "/orders"), (Some("all".into()), 2));
        assert_eq!(sid(&[], "/admin/x").0, Some("admin".into()));
        let gone = [(at("/logout"), "sid=; Max-Age=0; Path=/".to_owned())];
        assert_eq!(sid(&gone, "/login"), (None, 1));
    }
}
