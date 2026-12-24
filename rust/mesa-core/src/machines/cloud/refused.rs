//! What a cloud, or its program, refused, in a person's words and with the page that mends it.

use crate::cli::output::Failure;

/// The label and the address of a page.
pub type Page = (&'static str, &'static str);

#[derive(Debug)]
pub struct Refused {
    /// What it is, by its id.
    pub why: &'static str,
    pub message: String,
    pub link: Option<Page>,
}

impl Refused {
    pub fn new(why: &'static str, message: impl Into<String>) -> Refused {
        Refused {
            why,
            message: message.into(),
            link: None,
        }
    }

    pub fn with(mut self, link: Page) -> Refused {
        self.link = Some(link);
        self
    }

    /// The cloud's own program is not on this Mac.
    pub fn no_tool(short: &str, tool: &str, get: Page) -> Refused {
        let message = format!(
            "{short}'s tool, {tool}, is not on this Mac yet. Install it from {short}, then come back here."
        );
        Refused::new("no-tool", message).with(get)
    }

    pub fn slow(short: &str) -> Refused {
        Refused::new("slow", format!("{short} did not answer in time."))
    }

    pub fn unread(short: &str) -> Refused {
        Refused::new(
            "unread",
            format!("{short} gave an answer that Mesa cannot read."),
        )
    }

    pub fn sign_in_ended() -> Refused {
        Refused::new(
            "not-signed-in",
            "The sign-in was not finished in the browser. Try again.",
        )
    }

    pub fn signed_out(short: &str) -> Refused {
        let message = format!(
            "Mesa is not signed in to {short} any more. Sign in again with the same account."
        );
        Refused::new("signed-out", message)
    }

    pub fn place_full(short: &str) -> Refused {
        let message = format!(
            "{short} has no machine free in this place now. Choose another place, or try again later."
        );
        Refused::new("place-full", message)
    }

    /// The machine `name` was deleted there, not by Mesa.
    pub fn absent(short: &str, name: &str) -> Refused {
        let message = format!("{name} is not at {short} any more. Delete it here too.");
        Refused::new("missing", message)
    }

    pub fn turned_off(short: &str, name: &str) -> Refused {
        let message = format!("{name} is turned off at {short}. Start it there, then try again.");
        Refused::new("turned-off", message)
    }

    pub fn no_address(name: &str) -> Refused {
        let message = format!("{name} has no address yet. Try again in a minute.");
        Refused::new("no-address", message)
    }

    /// What was made is there, and does not have Mesa's mark any more.
    pub fn not_ours(short: &str, what: &str) -> Refused {
        let message = format!(
            "The tag mesa was changed on {what} at {short}, so Mesa cannot be sure that it made it and leaves it as it is."
        );
        Refused::new("not-ours", message)
    }

    pub fn still_there(short: &str) -> Refused {
        let message = format!("{short} does not show it as gone yet. Look again in a minute.");
        Refused::new("still-there", message)
    }
}

impl From<Failure> for Refused {
    fn from(failure: Failure) -> Refused {
        Refused::new("failed", failure.message)
    }
}

/// What a cloud's program said, as one plain line without an address of an account.
pub fn plain(said: &str) -> String {
    let shown: Vec<&str> = said
        .split_whitespace()
        .map(|word| match word.contains('@') {
            true => "(an account)",
            false => word,
        })
        .collect();
    crate::machines::link::plain(&shown.join(" "))
        .chars()
        .take(300)
        .collect()
}
