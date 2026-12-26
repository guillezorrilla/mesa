//! `mesa code credential`, as git asks it: what it wants on stdin, and the answer on stdout, for a host with a
//! sign-in and over https alone. For any other it says nothing.

use std::io::Read;

use super::bitbucket::token;
use super::github::choice;
use super::hosts::of;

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
    match choice::signed(host, said("path").unwrap_or_default(), said("username")) {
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
