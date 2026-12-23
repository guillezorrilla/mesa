//! What a Managed config may hold: the profile's keys it may set, checked as `config.yaml` checks
//! them, the keys only it has, with a check of their own, and the ones that stay the person's.
//! A key in none of the lists makes the file invalid: a misspelled one would otherwise leave on what
//! the company turned off, with nobody told.

use std::sync::LazyLock;

use serde_json::{Map, Value, json};

use super::{Managed, put};
use crate::sessions::share::bucket::is_endpoint;
use crate::shared::schema::*;

/// The keys of `config.yaml` a company may set, each replaced whole.
const PROFILE: &[&str] = &[
    "defaultAgent",
    "agents.claude.skipPermissions",
    "agents.codex.approvalPolicy",
    "agents.codex.sandbox",
    "agents.codex.bypass",
    "agents.antigravity.skipPermissions",
    "agents.antigravity.mode",
    "agents.antigravity.sandbox",
    "run.permissionMode",
    "run.allowedTools",
    "sharing.enabled",
    "sharing.store",
    // All five of its fields or none.
    "sharing.bucket",
    "update.channel",
    "decisions.model",
    "decisions.threshold",
    "decisions.experimental",
    "decisions.cloudflareAccount",
    "usage.polling.claude",
    "usage.polling.codex",
    "usage.limits.antigravity",
    "usage.dailyAlertUsd",
    "usage.weeklyAlertUsd",
    "usage.monthlyAlertUsd",
    "usage.limitWarnAt",
    "usage.prices",
    "phone.push",
    "logs.gcp",
    "logs.cloudTab",
    "logs.mask",
    "logs.prodAsk",
    "logs.askModel",
    "logs.fixProjects",
    "sessions.log",
    "sessions.guidelines",
    "sessions.coordinatorAllows",
    "sessions.continueAfterLimit",
    "sessions.prEvents",
    "sessions.childReports",
    "sessions.sleepAfterMinutes",
    "sessions.workerSleepMinutes",
    "sessions.autoName",
    "git.commitMessageRecipe",
    "git.pullRequestRecipe",
    "worktrees.base",
    "worktrees.fetch",
    "worktrees.deleteBranch",
    "worktrees.cleanupAfterDays",
    "skills",
    "vaultCapture",
];

/// What stays the person's: their notes, the names of their secrets, commands Mesa would run as
/// them, their own Slack app, and how Mesa looks to them.
const NEVER: &[&str] = &[
    "vault",
    "keys",
    "worktrees.setup",
    "worktrees.setupWhile",
    "worktrees.teardown",
    "worktrees.location",
    "worktrees.customRoot",
    "worktrees.sparseDirectories",
    "worktrees.carry",
    "worktrees.carryIgnoredDirectories",
    "editor",
    "slack",
    "appearance",
    "terminal",
    "shortcuts",
    "sidebar",
    "projects",
    "grid",
    "application",
    "notifications",
    "onboarding",
    "logs.panel",
    "logs.views",
    "logs.recentProjects",
    "logs.starredProjects",
    "sessions.statusLineCost",
    "sessions.reportHoldSeconds",
    "sessions.keepAwake",
    "sessions.botView",
    "phone.awayAfter",
    "phone.finished",
];

/// What `sources.allowed` names beside the sources that sign in: a public web page.
pub(crate) const WEB: &str = "web";

/// The keys only the managed file has.
fn only() -> Vec<(&'static str, S)> {
    let name = || {
        opt(Text {
            trim: true,
            min: 1,
            max: 200,
        })
    };
    let names = || opt(Items(Box::new(filled(200)), 1, 100));
    let https = || Pattern(is_https, "must be an https:// address");
    static SOURCES: LazyLock<Vec<&str>> = LazyLock::new(|| {
        let sources = crate::sources::connection::SOURCES.iter();
        sources.map(|(source, _)| *source).chain([WEB]).collect()
    });
    vec![
        ("org.id", name()),
        ("org.name", name()),
        ("org.person", name()),
        ("agents.allowed", list(Enum(crate::profile::config::AGENTS))),
        ("guardrail", Enum(&["strict"])),
        (
            "broker.url",
            Pattern(is_endpoint, "must be https:// and a host"),
        ),
        ("update.check", Bool),
        ("installs", Bool),
        ("feedback", Bool),
        ("decisions.models", Bool),
        ("phone.pairing", Bool),
        ("slack.enabled", Bool),
        ("bots.enabled", Bool),
        ("logs.cloud", Bool),
        ("sources.allowed", list(Enum(&SOURCES))),
        ("forges.enabled", Bool),
        ("tools.install", Bool),
        ("headless.enabled", Bool),
        ("sharing.audience", Enum(&["company"])),
        (
            "sharing.companyKeys",
            Items(
                Box::new(Pattern(is_company_key, "must be 32 bytes in base64")),
                1,
                5,
            ),
        ),
        ("library.enabled", Bool),
        (
            "library.invitation",
            Pattern(is_invitation, "must be an invitation Mesa made"),
        ),
        ("library.profiles", names()),
        ("signIn.required", Bool),
        ("signIn.provider", Enum(&["google", "microsoft", "oidc"])),
        ("signIn.companies", names()),
        ("signIn.offlineGraceHours", int(1.0, 720.0)),
        ("signIn.issuer", https()),
        ("signIn.clientId", name()),
        ("signIn.clientSecret", filled(1000)),
        // A provider that matches the loopback address with its port; one a person can listen on.
        ("signIn.port", int(1024.0, 65535.0)),
        (
            "audit.sink",
            // A bucket's own kind is its sink's.
            Union(vec![
                obj(vec![("kind", opt(Enum(&["folder"]))), ("dir", AbsPath)]),
                obj(vec![
                    ("kind", opt(Enum(&["https", "splunk", "datadog"]))),
                    ("url", https()),
                    ("tokenKey", filled(200)),
                ]),
                crate::profile::config::bucket_shape(),
            ]),
        ),
        // What the company calls this Mac.
        ("audit.mac", name()),
        ("audit.profiles", names()),
        ("audit.projects", names()),
    ]
}

fn is_https(text: &str) -> bool {
    url::Url::parse(text).is_ok_and(|url| {
        url.scheme() == "https"
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

fn is_invitation(text: &str) -> bool {
    crate::library::invitation::Invitation::read(text).is_ok()
}

fn is_company_key(text: &str) -> bool {
    company_key(text).is_some()
}

/// The 32 bytes of one of `sharing.companyKeys`.
pub(crate) fn company_key(text: &str) -> Option<[u8; 32]> {
    let plain = text.strip_suffix('=').filter(|_| text.len() == 44)?;
    let url_safe = plain.replace('+', "-").replace('/', "_");
    let key = crate::shared::base64url::decode(&url_safe)?;
    key.try_into().ok()
}

/// Whether `dotted` is `of` or inside it.
pub(super) fn within(dotted: &str, of: &str) -> bool {
    dotted
        .strip_prefix(of)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// Whether a managed config may hold `dotted`, so a rule asked by a misspelled key is found in a test.
pub(crate) fn known(dotted: &str) -> bool {
    PROFILE.contains(&dotted) || only().iter().any(|(key, _)| *key == dotted)
}

/// The settings of `tree`, each known and well formed, or what is wrong with the first that is not.
pub(super) fn sorted(tree: Map<String, Value>) -> Result<Managed, String> {
    let shapes = only();
    let mut managed = Managed {
        profile: Vec::new(),
        only: json!({}),
        names: Vec::new(),
    };
    let mut left: Vec<(String, Value)> = tree.into_iter().rev().collect();
    // The profile's keys are checked together, as one file of theirs is.
    let mut config = json!({"vault": "/"});
    while let Some((at, value)) = left.pop() {
        if PROFILE.contains(&at.as_str()) {
            put(&mut config, &at, value);
            managed.names.push(at);
            continue;
        }
        if let Some((_, shape)) = shapes.iter().find(|(key, _)| *key == at) {
            let checked = check(shape, Some(&value)).map_err(|issues| said(&at, &issues))?;
            put(&mut managed.only, &at, checked.unwrap_or_default());
            managed.names.push(at);
            continue;
        }
        let known = PROFILE.iter().chain(shapes.iter().map(|(key, _)| key));
        let section = known.into_iter().any(|key| within(key, &at));
        match value {
            Value::Object(fields) if section => {
                let fields = fields.into_iter().rev();
                left.extend(fields.map(|(key, value)| (format!("{at}.{key}"), value)));
            }
            _ if section => return Err(format!("{at} must be a dictionary")),
            _ if NEVER.iter().any(|key| within(&at, key)) => {
                return Err(format!("{at} may not be managed"));
            }
            _ => {
                return Err(format!(
                    "{at} is not a key this Mesa knows; this Mesa may be older than it"
                ));
            }
        }
    }
    let config = crate::profile::config::checked(&config).map_err(|issues| said("", &issues))?;
    for key in managed
        .names
        .iter()
        .filter(|n| PROFILE.contains(&n.as_str()))
    {
        let value = key.split('.').fold(&config, |node, key| &node[key]);
        managed.profile.push((key.clone(), value.clone()));
    }
    together(&managed)?;
    Ok(managed)
}

/// What a single key's check does not see.
fn together(managed: &Managed) -> Result<(), String> {
    let is = |key: &str, value: Value| managed.profile(key) == Some(&value);
    if is("agents.codex.bypass", json!(false))
        && is("agents.codex.sandbox", json!("danger-full-access"))
    {
        return Err(
            "agents.codex.bypass false allows no agents.codex.sandbox danger-full-access".into(),
        );
    }
    if is("agents.claude.skipPermissions", json!(false))
        && is("run.permissionMode", json!("bypassPermissions"))
    {
        return Err(
            "agents.claude.skipPermissions false allows no run.permissionMode bypassPermissions"
                .into(),
        );
    }
    let set = |key: &str| !managed.only(key).is_null();
    let need = |given: bool, key: &str, why: &str| match given && !set(key) {
        true => Err(format!("{why} needs {key}")),
        false => Ok(()),
    };
    let audience = set("sharing.audience");
    need(audience, "sharing.companyKeys", "sharing.audience")?;
    need(set("audit.sink"), "audit.profiles", "audit.sink")?;
    // Without a profile nobody would be in it, and nothing would say so.
    let library = set("library.invitation");
    need(library, "library.profiles", "library.invitation")?;
    let required = managed.only("signIn.required") == true;
    need(required, "signIn.provider", "signIn.required")?;
    let secret = set("signIn.clientSecret");
    need(secret, "signIn.clientId", "signIn.clientSecret")?;
    let provider = managed.only("signIn.provider").as_str();
    let oidc = provider == Some("oidc");
    need(oidc, "signIn.issuer", "signIn.provider oidc")?;
    need(oidc, "signIn.clientId", "signIn.provider oidc")?;
    let Some(preset) = provider.filter(|_| !oidc) else {
        // Its issuer is the company, so a list would say nothing.
        return match oidc && set("signIn.companies") {
            true => Err("signIn.companies is for signIn.provider google and microsoft".into()),
            false => Ok(()),
        };
    };
    // Without a list anyone's company would do.
    need(
        true,
        "signIn.companies",
        &format!("signIn.provider {preset}"),
    )?;
    if set("signIn.issuer") {
        return Err("signIn.issuer is for signIn.provider oidc".into());
    }
    let own = preset == "google" && set("signIn.clientId");
    need(own, "signIn.clientSecret", "signIn.clientId of Google")
}

/// The first of `issues`, in the value at `at` or, with none, in the profile's keys. It never
/// repeats a value.
fn said(at: &str, issues: &[Issue]) -> String {
    let Some(issue) = issues.first() else {
        return format!("{at} does not read");
    };
    let inside = issue.path.iter().map(String::as_str);
    let mut path: Vec<&str> = at
        .split('.')
        .filter(|p| !p.is_empty())
        .chain(inside)
        .collect();
    path.extend(issue.keys.first().map(String::as_str));
    format!("{}: {}", path.join("."), issue.message)
}
