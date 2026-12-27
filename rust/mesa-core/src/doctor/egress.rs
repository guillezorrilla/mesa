//! `mesa doctor`'s `egress`: what Mesa sends off this Mac (docs/spikes/managed-config.md), where to, and
//! whether the company decides it. A place Mesa sends to gets its row here.

use serde_json::{Value, json};

use crate::profile::managed::{self, Managed, WEB, rules};
use crate::sources::calls;
use crate::sources::connection::SOURCES;

/// One row: what is sent, where to (none: nothing is), and the managed keys that govern it.
struct Row<'a> {
    what: String,
    to: Option<String>,
    keys: &'a [&'a str],
}

/// Where a source's API is.
fn api(source: &str) -> &'static str {
    match source {
        "atlassian" => crate::tickets::jira::API,
        "notion" => calls::NOTION_API,
        "clickup" => calls::CLICKUP_API,
        "linear" => calls::LINEAR_API,
        _ => calls::GITHUB_API,
    }
}

/// Every row, for the profile's `config` with the managed values over it.
pub(super) fn rows(config: &Value) -> Vec<Value> {
    // While the file is broken nothing is sent, and that is the company's doing.
    let managed = managed::current().ok();
    let managed = managed.as_ref().map(Option::as_ref);
    let row = |Row { what, to, keys }: Row| {
        let to = to.filter(|_| managed.is_some());
        let by_them = |m: &Managed| keys.iter().any(|key| m.sets(key));
        json!({"what": what, "to": to.as_deref().unwrap_or("off"),
            "managed": managed.is_none_or(|m| m.is_some_and(by_them))})
    };
    let mut rows: Vec<Value> = mesas(config).into_iter().map(row).collect();
    rows.extend(services(config).into_iter().map(row));
    // Asked for by the company alone, so a Mac without one has no such row.
    let signs_in = managed.flatten().and_then(crate::signin::address);
    rows.extend(signs_in.map(|to| {
        row(Row {
            what: "Company sign-in".into(),
            to: Some(to),
            keys: &["signIn.provider"],
        })
    }));
    // No rule stops these: an act of the person, on what they chose.
    for (what, to) in [
        (
            "Git fetch, pull, push and clone",
            "each project's own remotes",
        ),
        ("The app's browser", "the page you open"),
        (
            "A machine Mesa makes at a cloud",
            "Google, Amazon or Microsoft, and checkip.amazonaws.com for this Mac's address",
        ),
    ] {
        rows.push(json!({"what": what, "to": to, "managed": false}));
    }
    rows
}

/// `to` unless the switch `key` is off.
fn unless(key: &str, to: impl Into<String>) -> Option<String> {
    (!rules::off(key)).then(|| to.into())
}

/// What goes to Mesa's own services, or to a store of shares.
fn mesas(config: &Value) -> Vec<Row<'static>> {
    let broker = crate::sources::fetch::broker();
    let sharing = &config["sharing"];
    let shares = sharing["enabled"] != false;
    let own = sharing["store"] == "own";
    let forced = |store: &str| {
        let managed = managed::current().ok().flatten();
        managed.is_some_and(|m| m.profile("sharing.store").is_some_and(|s| s == store))
    };
    let text = |key: &str| sharing["bucket"][key].as_str().unwrap_or_default();
    let bucket = format!("{}/{}", text("endpoint"), text("bucket"));
    let row = |what: &str, to: Option<String>, keys| Row {
        what: what.to_owned(),
        to,
        keys,
    };
    // What the file says, whichever profile asks: doctor's managed check tells one it is not for.
    let collected = managed::current().ok().flatten();
    let collected = collected.and_then(|m| crate::audit::sending::sink::address(&m));
    let signs_in = SOURCES.iter().any(|(id, _)| rules::source(id).is_ok());
    vec![
        row("Your company's audit log", collected, &["audit.sink"]),
        row(
            "Your company library",
            unless("library.enabled", "its repository, at GitHub or Bitbucket"),
            &["library.enabled", "library.invitation"],
        ),
        row(
            "Sign-in to a source",
            signs_in.then(|| broker.clone()),
            &["broker.url", "sources.allowed"],
        ),
        row(
            "Feedback",
            unless("feedback", &broker),
            &["broker.url", "feedback"],
        ),
        row(
            "The phone, through the broker",
            unless("phone.pairing", &broker),
            &["broker.url", "phone.pairing"],
        ),
        row(
            "Phone notices",
            unless("phone.pairing", &broker).filter(|_| config["phone"]["push"] != "never"),
            &["broker.url", "phone.pairing", "phone.push"],
        ),
        row(
            "The phone, direct",
            unless("phone.pairing", "the paired phone"),
            &["phone.pairing"],
        ),
        row(
            "Shares in Mesa's store",
            (shares && !forced("own")).then(|| broker.clone()),
            &["broker.url", "sharing.enabled", "sharing.store"],
        ),
        row(
            "Shares in a bucket of your own",
            (shares && !forced("mesa") && (own || sharing["bucket"].is_object())).then_some(bucket),
            &["sharing.enabled", "sharing.store", "sharing.bucket"],
        ),
        row(
            "Setting up a bucket of your own",
            crate::sessions::share::company::may_set_up(None)
                .is_ok()
                .then(|| "AWS, Google Cloud, Cloudflare or Backblaze, as you choose".to_owned()),
            &["sharing.enabled", "sharing.store", "sharing.bucket"],
        ),
        row(
            "Reading a share",
            unless(
                "sharing.enabled",
                format!("{broker}, or the bucket its link names"),
            ),
            &["broker.url", "sharing.enabled"],
        ),
        row(
            "Update check and download",
            unless("update.check", crate::release::update::RELEASES_PAGE),
            &["update.check", "update.channel"],
        ),
        row(
            "Install count",
            crate::release::installs::sends().then_some(broker),
            &["broker.url", "installs"],
        ),
    ]
}

/// What goes to a service of someone else, with the person's own sign-in there.
fn services(config: &Value) -> Vec<Row<'static>> {
    let row = |what: &str, to: Option<String>, keys| Row {
        what: what.to_owned(),
        to,
        keys,
    };
    let model = match config["decisions"]["model"].as_str() {
        Some("jev") => Some("https://api.typesafe.ai"),
        Some("clef") => Some("https://api.cloudflare.com"),
        _ => None,
    };
    let polls = |on: &Value, to: &str| (on != "off").then(|| to.to_owned());
    let polling = &config["usage"]["polling"];
    let provider = "the agent's own provider";
    let mut rows = vec![
        row(
            "Decision models",
            model.and_then(|to| unless("decisions.models", to)),
            &["decisions.models", "decisions.model"],
        ),
        row(
            "Model list prices",
            crate::usage::catalog::url().map(str::to_owned),
            &["update.check", "sources.allowed"],
        ),
        row(
            "Claude's limits",
            polls(&polling["claude"], "https://api.anthropic.com"),
            &["usage.polling.claude"],
        ),
        row(
            "Codex's account",
            polls(&polling["codex"], "OpenAI, through Codex"),
            &["usage.polling.codex"],
        ),
        row(
            "Antigravity's limits",
            polls(
                &config["usage"]["limits"]["antigravity"],
                "Google, through agy",
            ),
            &["usage.limits.antigravity"],
        ),
        row(
            "Slack",
            unless("slack.enabled", "https://slack.com").filter(|_| config["slack"].is_object()),
            &["slack.enabled"],
        ),
        row(
            "Cloud Logs",
            unless("logs.cloud", "Google Cloud, through gcloud and its APIs"),
            &["logs.cloud"],
        ),
        row(
            "Pull requests and builds",
            unless(
                "forges.enabled",
                "GitHub, Bitbucket and Jira, through gh and twg",
            ),
            &["forges.enabled"],
        ),
        row(
            "Installing a tool",
            unless("tools.install", "Homebrew, through brew")
                .filter(|_| !crate::shared::system::linux()),
            &["tools.install"],
        ),
        row(
            "Agents Mesa starts by itself",
            unless("headless.enabled", provider),
            &["headless.enabled", "agents.allowed"],
        ),
        row(
            "Names for sessions",
            unless("sessions.autoName", provider)
                .filter(|_| rules::on("headless.enabled").is_ok())
                .filter(|_| {
                    managed::current().is_ok_and(|m| {
                        m.is_none_or(|m| {
                            crate::profile::config::AGENTS
                                .iter()
                                .any(|a| crate::profile::managed::agents::allowed(&m, a))
                        })
                    })
                })
                .filter(|_| config["sessions"]["autoName"] != false),
            &["sessions.autoName", "headless.enabled", "agents.allowed"],
        ),
        row(
            "Bots",
            unless("bots.enabled", provider),
            &["bots.enabled", "agents.allowed"],
        ),
    ];
    let allowed = |id: &str, to: &str| rules::source(id).is_ok().then(|| to.to_owned());
    for (id, label) in SOURCES {
        let what = format!("{label}, its items and tickets");
        rows.push(row(&what, allowed(id, api(id)), &["sources.allowed"]));
    }
    rows.push(row(
        "A web page you import",
        allowed(WEB, "the page's host"),
        &["sources.allowed"],
    ));
    rows
}
