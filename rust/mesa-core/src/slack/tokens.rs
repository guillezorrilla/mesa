//! The Slack app's two tokens, kept in the Keychain as ADR-0014 keeps a Source's: two items under
//! service `mesa.<profile>.slack`.

use std::io::IsTerminal;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::context;
use crate::shared::keychain;

pub(crate) const ACCOUNTS: [&str; 2] = ["app-token", "bot-token"];
const APP: &str = "xapp-";
const BOT: &str = "xoxb-";

/// No `Debug`: a token is never printed.
pub(crate) struct Tokens {
    /// The app-level token, which opens the socket.
    pub app: String,
    /// The bot token, which calls everything else.
    pub bot: String,
}

impl Tokens {
    /// The one of the two that `text` holds, whole or broken up by marks and spaces.
    pub(crate) fn held(&self, text: &str) -> Option<&str> {
        let bare = |s: &str| -> String { s.chars().filter(char::is_ascii_alphanumeric).collect() };
        let text = bare(text);
        [&*self.app, &*self.bot]
            .into_iter()
            .find(|token| text.contains(&bare(token)))
    }
}

pub(crate) fn service(profile: &str) -> String {
    format!("mesa.{profile}.slack")
}

/// The one of `words` that starts with `prefix`.
fn one(words: &[&str], prefix: &str, what: &str) -> Result<String, Failure> {
    let mut found = words.iter().filter(|w| w.starts_with(prefix));
    match (found.next(), found.next()) {
        (Some(token), None) if token.len() > prefix.len() && token.is_ascii() => {
            Ok((*token).to_owned())
        }
        _ => Err(Failure::usage(format!(
            "give one {what}, which starts with {prefix}: type it at the prompt or pipe it in"
        ))),
    }
}

/// What was typed at a hidden prompt for each of `asks`, or piped in.
fn secret(asks: &[&str]) -> Result<String, Failure> {
    let unread = || Failure::internal("the tokens could not be read");
    if !std::io::stdin().is_terminal() {
        let piped = crate::cli::piped::read_stdin().ok_or_else(unread)?;
        return Ok(String::from_utf8_lossy(&piped).into_owned());
    }
    let typed: Option<Vec<String>> = asks
        .iter()
        .map(|a| crate::cli::ask_secret::ask(a))
        .collect();
    Ok(typed.ok_or_else(unread)?.join("\n"))
}

/// Both tokens, typed at hidden prompts or piped in.
pub(crate) fn given() -> Result<Tokens, Failure> {
    parse(&secret(&[
        "App-level token (xapp-): ",
        "Bot token (xoxb-): ",
    ])?)
}

/// The bot token alone, given the same way.
pub(crate) fn given_bot() -> Result<String, Failure> {
    let given = secret(&["Bot token (xoxb-): "])?;
    one(
        &given.split_whitespace().collect::<Vec<_>>(),
        BOT,
        "bot token",
    )
}

/// The two tokens among `given`'s words, in either order. The refusal names only the prefix.
pub(crate) fn parse(given: &str) -> Result<Tokens, Failure> {
    let words: Vec<&str> = given.split_whitespace().collect();
    let tokens = Tokens {
        app: one(&words, APP, "app-level token")?,
        bot: one(&words, BOT, "bot token")?,
    };
    if words.len() > 2 {
        return Err(Failure::usage("give the two tokens and nothing else"));
    }
    Ok(tokens)
}

fn answered<T>(read: Option<Result<T, String>>) -> Result<T, Failure> {
    keychain::answered(read).map_err(Failure::internal)
}

/// Both tokens; none when either is missing.
pub(crate) fn read(profile: &str) -> Result<Option<Tokens>, Failure> {
    let get = |account| answered(keychain::get(&service(profile), account));
    let [app, bot] = ACCOUNTS;
    Ok(match (get(app)?, get(bot)?) {
        (Some(app), Some(bot)) => Some(Tokens { app, bot }),
        _ => None,
    })
}

/// Both tokens of the call's profile.
pub(crate) fn of(call: &Call) -> Result<Option<Tokens>, Failure> {
    read(&context::current(call))
}

/// The bot token, none when the Keychain has none or does not answer.
pub(crate) fn bot(call: &Call) -> Option<String> {
    Some(of(call).ok()??.bot)
}

pub(crate) fn write(profile: &str, tokens: &Tokens) -> Result<(), Failure> {
    for (account, token) in ACCOUNTS.into_iter().zip([&tokens.app, &tokens.bot]) {
        answered(keychain::set(&service(profile), account, token))?;
    }
    Ok(())
}

/// Both items deleted: false when there was neither.
pub(crate) fn remove(profile: &str) -> Result<bool, Failure> {
    let mut removed = false;
    for account in ACCOUNTS {
        removed |= answered(keychain::delete(&service(profile), account))?;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_tokens_are_told_apart_by_their_prefix_and_never_quoted() {
        let tokens = parse("xoxb-1-tide\nxapp-1-cove\n").ok().unwrap();
        assert_eq!((&*tokens.app, &*tokens.bot), ("xapp-1-cove", "xoxb-1-tide"));
        for bad in [
            "",
            "xapp-1-cove",
            "xoxp-1-tide xapp-1-cove",
            "xoxb- xapp-1-cove",
            "xoxb-1-tide xoxb-2-tide xapp-1-cove",
            "xoxb-1-tide xapp-1-cove more",
        ] {
            let refused = parse(bad).err().unwrap().message;
            assert!(
                !refused.contains("tide") && !refused.contains("cove"),
                "{refused}"
            );
        }
    }
}
