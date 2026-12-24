//! The state of a machine's hosts, in words.

use serde_json::Value;

fn text<'a>(of: &'a Value, key: &str) -> &'a str {
    of[key].as_str().unwrap_or_default()
}

fn accounts(host: &Value) -> Vec<&Value> {
    host["accounts"].as_array().into_iter().flatten().collect()
}

fn project(project: &Value, host: &Value) -> String {
    let (name, at) = (text(project, "name"), text(host, "name"));
    let several = accounts(host).len() > 1;
    let alias = text(project, "alias");
    let why = match text(project, "why") {
        "" if alias.is_empty() => match text(project, "account") {
            "" => "git gets to it".to_owned(),
            account => format!("git gets to it as {account}"),
        },
        "" => format!("git gets to it as {alias}, with a key of its own"),
        "not-signed-in" => format!("not signed in to {at}"),
        "ended" => format!("the sign-in to {at} has ended: sign in again"),
        "own-way" => format!(
            "git has another way to {at} for it, which does not work: look at its remote and at git's settings there"
        ),
        "no-access" if several => {
            format!("no account here can read it at {at}: add another account")
        }
        "no-access" => format!("{at} has none, or not for this account"),
        "choose" => format!(
            "more than one account can read it: choose one with --use {name} --account <name>"
        ),
        "alias" => {
            let of = match text(project, "aliasOf") {
                "" => String::new(),
                of => format!(", which is {of} on this Mac"),
            };
            format!(
                "its remote says {alias}{of}, and this machine's SSH does not know it. Add it to ~/.ssh/config there with a key of its own, or change the remote"
            )
        }
        "no-button" => format!("Mesa has no sign-in for {at}: set git up for it there yourself"),
        _ => format!("{at} did not answer"),
    };
    format!("  {name}: {why}")
}

pub fn lines(state: &Value) -> String {
    let list = |key: &str| state[key].as_array().cloned().unwrap_or_default();
    let mut lines = Vec::new();
    for host in list("hosts") {
        let account = text(&host, "account");
        let all = accounts(&host);
        let standing = match text(&host, "state") {
            "signed-in" if all.len() > 1 => {
                let each = all.iter().map(|one| match one["ended"] == true {
                    true => format!("{} (ended: sign in again)", text(one, "name")),
                    false => text(one, "name").to_owned(),
                });
                format!("signed in as {}", each.collect::<Vec<_>>().join(", "))
            }
            "signed-in" if account.is_empty() => "signed in".to_owned(),
            "signed-in" => format!("signed in as {account}"),
            "ended" => "the sign-in has ended: sign in again".to_owned(),
            "unfinished" => "the sign-in is not finished".to_owned(),
            "no-button" => "Mesa has no sign-in for it".to_owned(),
            "unknown" => "it did not say whether it is signed in".to_owned(),
            _ => "not signed in".to_owned(),
        };
        lines.push(format!("{}: {standing}", text(&host, "name")));
        if let Some(active) = all.iter().find(|one| one["active"] == true)
            && all.len() > 1
        {
            lines.push(format!(
                "  gh typed there uses {}. For another account, put this before it: GH_TOKEN=$(gh auth token --user <name>)",
                text(active, "name")
            ));
        }
        if host["extra"] == false {
            lines.push(
                "  --atlassian adds Jira, Confluence, and twg typed by you or an agent".to_owned(),
            );
        }
        let its = host["projects"].as_array();
        lines.extend(its.into_iter().flatten().map(|one| project(one, &host)));
    }
    if lines.is_empty() {
        lines.push("No project here has a remote.".to_owned());
    }
    let own = &state["identity"];
    lines.push(match (text(own, "name"), text(own, "email")) {
        ("", _) | (_, "") => "Commits: git has no name and email yet".to_owned(),
        (name, email) => format!("Commits: {name}, {email}"),
    });
    for one in list("waits") {
        lines.push(format!(
            "The {} {} works on {}, which needs {}",
            text(&one, "kind"),
            text(&one, "name"),
            text(&one, "project"),
            text(&one, "host")
        ));
    }
    lines.join("\n")
}
