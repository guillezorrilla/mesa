//! update/service.ts `updateService` and the CLI's commands/update.ts: `update channel` (read or
//! set through `config.set`), `update check`, `update revoked` and `update install`. The feeds and
//! revoked.json are read through shared/net/http.rs (a debug build sends them to MESA_TEST_BASE_URL). The
//! install count (installs.rs) goes beside each check.

use std::cmp::Ordering;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};
use crate::release::semver::{compare, parse};

/// feeds.ts RELEASES_PAGE, FEEDS, REVOKED_LIST and UPDATE_LINK.
pub(crate) const RELEASES_PAGE: &str = "https://github.com/guillezorrilla/mesa/releases";
const STABLE_FEED: &str =
    "https://github.com/guillezorrilla/mesa/releases/latest/download/latest.json";
const BETA_FEED: &str = "https://github.com/guillezorrilla/mesa/releases/download/beta/latest.json";
const REVOKED_LIST: &str =
    "https://github.com/guillezorrilla/mesa/releases/download/beta/revoked.json";
const UPDATE_LINK: &str = "mesa://update/install";
/// REQUEST_TIMEOUT_MS.
const REQUEST_TIMEOUT_S: u64 = 30;
/// The message of fetch's rejection at an `AbortSignal.timeout`.
const ABORTED: &str = "The operation was aborted due to timeout";

/// A release a feed names.
struct Release {
    feed: &'static str,
    version: String,
    parsed: crate::release::semver::Version,
    notes: Option<String>,
    /// Each system's file and its signature.
    platforms: Value,
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    Some(match call.name.as_str() {
        "update channel" => channel_command(call),
        "update check" => match check(call) {
            Ok(data) => say_data(json, &data, &describe(&data)),
            Err(message) => fail(json, "internal", &message),
        },
        "update revoked" => {
            let list = revocations();
            let data = revocation_of(&list, current()).map_or(Value::Null, |r| r.clone());
            let text = match data["reason"].as_str() {
                Some(reason) => format!("Revoked: {reason}"),
                None => "This version is not revoked.".to_owned(),
            };
            say_data(json, &data, &text)
        }
        // "update install", the last the unit routes here.
        _ => install(call),
    })
}

fn current() -> &'static str {
    &crate::cli::table::table().version
}

fn channel_command(call: &Call) -> ExitCode {
    let json = call.json;
    let Some(channel) = call.one("channel") else {
        let channel = channel(call);
        return say_data(json, &json!({"channel": channel}), &channel);
    };
    if !["stable", "beta"].contains(&channel) {
        return usage_error(json, "channel must be one of stable, beta");
    }
    // `config.set('update.channel', to)`, which records no receipt of its own kind.
    match crate::profile::config_set::set(call, "update.channel", json!(channel)) {
        Ok(_) => {}
        Err(code) => return code,
    }
    let data = json!({"channel": channel, "receipt": null});
    say_data(
        json,
        &data,
        &format!("Updates follow the {channel} channel."),
    )
}

/// `channel()`: the config's, else one that follows the running version; a config that is
/// missing or does not read (`configIfAny`) gives the default. The company's stands above both; while
/// its file is broken no update command answers (managed/gate.rs).
fn channel(call: &Call) -> String {
    if let Some(theirs) = crate::profile::managed::agents::value("update.channel") {
        return theirs;
    }
    let file = crate::profile::context::path_of(call, "config");
    let config = crate::profile::config::read(std::path::Path::new(&file))
        .ok()
        .flatten();
    let chosen = config
        .as_ref()
        .and_then(|c| c["update"]["channel"].as_str());
    let beta = parse(current()).is_some_and(|v| crate::release::semver::prerelease(&v));
    chosen
        .unwrap_or(if beta { "beta" } else { "stable" })
        .to_owned()
}

/// One bounded GET: the response, or fetch's rejection message.
fn get(url: &str) -> Result<crate::shared::net::http::Response, String> {
    let answered =
        crate::shared::net::http::request_within("GET", url, &[], None, Some(REQUEST_TIMEOUT_S))
            .unwrap_or_else(|| Err("fetch failed".to_owned()));
    answered.map_err(|why| {
        if why == crate::shared::net::http::TIMED_OUT {
            ABORTED.to_owned()
        } else {
            why
        }
    })
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(crate::shared::formats::schema::is_js_space)
}

/// ManifestSchema: a semver `version`, optional string `notes`, and `platforms` each with a
/// string `signature` and a `url` the URL parser takes (zod's `.url()`, URL.canParse).
fn manifest_of(feed: &'static str, body: &Value) -> Option<Release> {
    let o = body.as_object()?;
    let version = o.get("version")?.as_str()?;
    let parsed = parse(version)?;
    let notes = match o.get("notes") {
        None => None,
        Some(Value::String(notes)) => Some(notes.clone()),
        Some(_) => return None,
    };
    let platforms = o.get("platforms")?;
    for platform in platforms.as_object()?.values() {
        let platform = platform.as_object()?;
        platform.get("signature")?.as_str()?;
        url::Url::parse(js_trim(platform.get("url")?.as_str()?)).ok()?;
    }
    Some(Release {
        feed,
        version: version.to_owned(),
        parsed,
        notes,
        platforms: platforms.clone(),
    })
}

/// `manifest(feed)`: none for a channel with no release yet (404); a failed read is the error.
fn manifest(feed: &'static str) -> Result<Option<Release>, String> {
    let response = get(feed)?;
    if response.status == 404 {
        return Ok(None);
    }
    if !response.ok() {
        return Err(format!("{feed} answered HTTP {}", response.status));
    }
    response
        .json()
        .flatten()
        .as_ref()
        .and_then(|b| manifest_of(feed, b))
        .map(Some)
        .ok_or_else(|| format!("{feed} is not an update manifest"))
}

/// `revocations()`: revoked.json's entries; a failed or malformed read lists none.
fn revocations() -> Vec<Value> {
    let Ok(response) = get(REVOKED_LIST) else {
        return Vec::new();
    };
    if !response.ok() {
        return Vec::new();
    }
    let entries = |body: &Value| -> Option<Vec<Value>> {
        if body.get("schemaVersion")?.as_f64()? != 1.0 {
            return None;
        }
        body.get("revokedVersions")?
            .as_array()?
            .iter()
            .map(|e| {
                let version = e.get("version")?.as_str()?;
                let reason = e.get("reason")?.as_str()?;
                Some(json!({"version": version, "reason": reason}))
            })
            .collect()
    };
    response
        .json()
        .flatten()
        .as_ref()
        .and_then(entries)
        .unwrap_or_default()
}

/// `revocationOf`: the entry whose version or range takes `version` (prereleases included).
fn revocation_of<'a>(list: &'a [Value], version: &str) -> Option<&'a Value> {
    list.iter().find(|e| {
        crate::release::semver_range::satisfies(version, e["version"].as_str().unwrap_or_default())
    })
}

/// `check()`: the newest release on the channel not revoked, and whether this version is.
fn check(call: &Call) -> Result<Value, String> {
    newest(call).map(|(data, _)| data)
}

/// `check`'s answer, and the `platforms` of the release it names.
fn newest(call: &Call) -> Result<(Value, Value), String> {
    let on = channel(call);
    let feeds: &[&'static str] = if on == "beta" {
        &[BETA_FEED, STABLE_FEED]
    } else {
        &[STABLE_FEED]
    };
    // Promise.all: every feed and revoked.json read at once.
    // shortcut: when two feeds fail, the first in feed order is reported, where core reports the
    // first to fail in time; only two failing feeds with different reasons can tell.
    let (found, list) = std::thread::scope(|s| {
        let reads: Vec<_> = feeds.iter().map(|f| s.spawn(move || manifest(f))).collect();
        let list = s.spawn(revocations);
        let count = s.spawn(|| crate::release::installs::ping(&on));
        let found: Vec<_> = reads
            .into_iter()
            .map(|r| r.join().unwrap_or_else(|_| Err("fetch failed".to_owned())))
            .collect();
        let _ = count.join();
        (found, list.join().unwrap_or_default())
    });
    let mut releases = Vec::new();
    for read in found {
        if let Some(release) = read? {
            releases.push(release);
        }
    }
    let mut best: Option<&Release> = None;
    for release in releases
        .iter()
        .filter(|r| revocation_of(&list, &r.version).is_none())
    {
        if best.is_none_or(|b| compare(&release.parsed, &b.parsed) == Ordering::Greater) {
            best = Some(release);
        }
    }
    // A running version that is no semver (a build's own) is older than any release.
    let available = match (best, parse(current())) {
        (Some(b), Some(running)) => compare(&b.parsed, &running).is_gt(),
        (Some(_), None) => true,
        (None, _) => false,
    };
    let mut data = Map::new();
    data.insert("current".into(), json!(current()));
    data.insert("channel".into(), json!(on));
    data.insert("available".into(), json!(available));
    if let Some(best) = best {
        data.insert("latest".into(), json!(best.version));
        data.insert("feed".into(), json!(best.feed));
        if let Some(notes) = best.notes.as_ref().filter(|n| !n.is_empty()) {
            data.insert("notes".into(), json!(notes));
        }
    }
    if let Some(revoked) = revocation_of(&list, current()) {
        data.insert("revoked".into(), revoked.clone());
    }
    data.insert("page".into(), json!(RELEASES_PAGE));
    let platforms = best.map_or(Value::Null, |best| best.platforms.clone());
    Ok((Value::Object(data), platforms))
}

/// The CLI's `describe`.
fn describe(found: &Value) -> String {
    let s = |k: &str| found[k].as_str().unwrap_or_default().to_owned();
    let mut text = if found["available"] == true {
        format!(
            "Mesa {} is available (running {}, {} channel).",
            s("latest"),
            s("current"),
            s("channel")
        )
    } else {
        format!(
            "Mesa {} is up to date on the {} channel.",
            s("current"),
            s("channel")
        )
    };
    if let Some(reason) = found["revoked"]["reason"].as_str() {
        text.push_str(&format!("\nThis version is revoked: {reason}"));
    }
    text
}

/// bundle.ts `appBundle`: the installed Mesa.app this mesa runs inside
/// (`/^(.+\.app)\/Contents\/MacOS\/[^/]+$/`), not one on a disk image or translocated.
fn app_bundle(exe: &str) -> Option<&str> {
    let (head, name) = exe.rsplit_once('/')?;
    let app = head.strip_suffix("/Contents/MacOS")?;
    // `.` takes no line terminator.
    let any = |c: char| !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    let matched =
        !name.is_empty() && app.len() > 4 && app.ends_with(".app") && app.chars().all(any);
    (matched && !app.starts_with("/Volumes/") && !app.contains("/AppTranslocation/")).then_some(app)
}

/// `install()`: a newer version handed to the installed app (`open -a <app> mesa://update/install`), or
/// put in this binary's place on Linux, where there is no app.
fn install(call: &Call) -> ExitCode {
    let json = call.json;
    let (mut data, platforms) = match newest(call) {
        Ok(found) => found,
        Err(message) => return fail(json, "internal", &message),
    };
    if data["available"] != true {
        data["outcome"] = json!("up-to-date");
        let text = format!(
            "{} Nothing to install. Every release is at {RELEASES_PAGE}",
            describe(&data)
        );
        return say_data(json, &data, &text);
    }
    if crate::shared::system::linux() {
        let version = data["latest"].as_str().unwrap_or_default().to_owned();
        let path = match super::replace::with(&version, &platforms) {
            Ok(path) => path,
            Err(failed) => return failed.answer(json),
        };
        crate::shared::launch_agent::renew_listeners();
        data["outcome"] = json!("installed");
        data["path"] = json!(path);
        let text = format!("Mesa {version} is installed at {path}. Sessions that run go on.");
        return say_data(json, &data, &text);
    }
    let me = crate::shared::self_path::me().unwrap_or_default();
    let Some(app) = me.first().and_then(|exe| app_bundle(exe)) else {
        let message = format!(
            "This mesa is not part of an installed Mesa.app, so it cannot update itself. Download Mesa from {RELEASES_PAGE}"
        );
        return fail(json, "not_found", &message);
    };
    let command = format!("Command failed: /usr/bin/open -a {app} {UPDATE_LINK}");
    let Some(opened) = crate::shared::process::run("/usr/bin/open", &["-a", app, UPDATE_LINK], 10)
    else {
        // A run past its 10 s: execFile's kill.
        return fail(json, "internal", &format!("Cannot open {app}: {command}"));
    };
    if !opened.ok {
        // The runner's detail: stderr, stdout or execFile's message, trimmed.
        let detail = [&opened.stderr, &opened.stdout]
            .into_iter()
            .find(|t| !t.is_empty())
            .map_or(command.as_str(), |t| t.as_str());
        let message = format!("Cannot open {app}: {}", js_trim(detail));
        return fail(json, "internal", &message);
    }
    data["outcome"] = json!("handed-to-app");
    data["app"] = json!(app);
    let text = format!(
        "Mesa {} is available. {app} downloads and verifies it, then offers it: choose Install there.",
        data["latest"].as_str().unwrap_or_default()
    );
    say_data(json, &data, &text)
}

#[cfg(test)]
mod tests {
    use super::app_bundle;

    #[test]
    fn the_app_bundle_is_the_installed_one() {
        let exe = "/Applications/Mesa.app/Contents/MacOS/mesa";
        assert_eq!(app_bundle(exe), Some("/Applications/Mesa.app"));
        assert_eq!(
            app_bundle("/Volumes/Mesa/Mesa.app/Contents/MacOS/mesa"),
            None
        );
        assert_eq!(app_bundle("/usr/local/bin/node"), None);
        assert_eq!(app_bundle("/.app/Contents/MacOS/mesa"), Some("/.app"));
        assert_eq!(app_bundle(".app/Contents/MacOS/mesa"), None);
        assert_eq!(app_bundle("/a/x.app/Contents/MacOS/"), None);
    }
}
