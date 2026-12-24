//! The GitHub accounts gh is signed in to, and the command that puts a project on GitHub as one of
//! them: its token given to that one gh command, so the person's active account never switches.

use serde_json::{Value, json};

use crate::shared::process::shell_word;

/// The github.com accounts `gh auth status --json hosts` lists signed in, each with whether gh uses
/// it now and the command that creates the repository as it; none when gh is missing or answers
/// nothing it can read.
pub(crate) fn github() -> Vec<Value> {
    status().map_or_else(Vec::new, |status| listed(&status))
}

/// What `gh auth status --json hosts` says of github.com, none for a gh that has no such answer.
pub(crate) fn status() -> Option<Value> {
    let args = [
        "auth",
        "status",
        "--json",
        "hosts",
        "--hostname",
        "github.com",
    ];
    // gh exits 1 when one account's token fails, and still lists every one.
    let ran = crate::shared::process::run("gh", &args, 20);
    ran.and_then(|ran| serde_json::from_str(&ran.stdout).ok())
}

/// The accounts of `status`, as `gh auth status --json hosts` writes it.
fn listed(status: &Value) -> Vec<Value> {
    let accounts = status["hosts"]["github.com"]
        .as_array()
        .into_iter()
        .flatten();
    accounts
        .filter(|account| account["state"] == "success")
        .filter_map(|account| {
            let login = account["login"].as_str()?;
            Some(json!({"login": login, "active": account["active"] == true, "create": create(login)}))
        })
        .collect()
}

/// With no account signed in: install gh when it is missing, sign in on the web, then `gh repo create`.
pub(crate) fn sign_in_and_create() -> String {
    let install = crate::shared::programs::install::how("gh");
    format!(
        "command -v gh >/dev/null || {install} && {{ gh auth status >/dev/null 2>&1 || gh auth login --web; }} && gh repo create"
    )
}

/// `gh repo create`, asking its questions in the terminal, as `login`: its token read first, so a
/// login gh has no token for stops there and never falls back to the active account.
pub(crate) fn create(login: &str) -> String {
    format!(
        "token=\"$(gh auth token --hostname github.com --user {})\" && GH_TOKEN=\"$token\" gh repo create",
        shell_word(login)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_signed_in_account_creates_with_its_own_token() {
        let status = json!({"hosts": {"github.com": [
            {"state": "success", "active": true, "host": "github.com", "login": "pebble"},
            {"state": "success", "active": false, "host": "github.com", "login": "kelp-works"},
            {"state": "error", "active": false, "host": "github.com", "login": "gone"},
        ]}});
        let accounts = listed(&status);
        let logins: Vec<_> = accounts
            .iter()
            .map(|a| (&a["login"], &a["active"]))
            .collect();
        assert_eq!(
            logins,
            [
                (&json!("pebble"), &json!(true)),
                (&json!("kelp-works"), &json!(false))
            ]
        );
        assert_eq!(
            accounts[1]["create"],
            "token=\"$(gh auth token --hostname github.com --user 'kelp-works')\" && GH_TOKEN=\"$token\" gh repo create"
        );
        assert!(create("a'b").contains("--user 'a'\\''b')"));
        assert!(listed(&json!({})).is_empty());
    }
}
