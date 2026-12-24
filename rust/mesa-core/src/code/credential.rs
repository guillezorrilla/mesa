//! `mesa code credential`, as git asks it: what it wants on stdin, and the answer on stdout, for a host with a
//! sign-in and over https alone. For any other it says nothing.

use std::io::Read;

use super::hosts::{Host, of};
use super::{accounts, choice, token};

pub fn answer(operation: &str) {
    let mut asked = String::new();
    let _ = std::io::stdin().take(1 << 16).read_to_string(&mut asked);
    let said = |key: &str| {
        let mut lines = asked.lines().filter_map(|line| line.split_once('='));
        lines.find(|(name, _)| *name == key).map(|(_, value)| value)
    };
    if operation != "get" || said("protocol") != Some("https") {
        return;
    }
    let Some(host) = said("host").and_then(of) else {
        return;
    };
    if host.token.is_some() {
        if let Some(token) = token::kept(host) {
            println!("username={}\npassword={token}", token::USER);
        }
        return;
    }
    let repo = said("path").and_then(choice::repository);
    match github(host, repo.as_deref(), said("username")) {
        Ok(Some((account, token))) => println!("username={account}\npassword={token}"),
        // gh's one account, as gh itself answers.
        Ok(None) => {
            let args = ["auth", "git-credential", "get"];
            let ran = crate::shared::process::run_input("gh", &args, 30, Some(asked.as_bytes()));
            if let Some(ran) = ran.filter(|ran| ran.ok) {
                print!("{}", ran.stdout);
            }
        }
        Err(why) => {
            eprintln!("mesa: {why}");
            // Git ends, and asks nobody.
            println!("quit=1");
        }
    }
}

/// The account for `repo` and its token; none where gh has one account alone.
fn github(
    host: &Host,
    repo: Option<&str>,
    user: Option<&str>,
) -> Result<Option<(String, String)>, String> {
    let Some(repo) = repo else {
        return Ok(None);
    };
    let account = choice::of(host, repo, user).map_err(|stuck| stuck.words(repo))?;
    let Some(account) = account else {
        return Ok(None);
    };
    let token = accounts::token(&account)
        .ok_or_else(|| format!("gh gave no token for {account}, the account that {repo} uses"))?;
    Ok(Some((account, token)))
}
