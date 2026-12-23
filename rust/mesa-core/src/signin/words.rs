//! What a person is told when a sign-in does not hold or did not work, with what they can do.

use serde_json::json;

use crate::cli::output::Failure;
use crate::profile::managed::Managed;
use crate::signin::exchange::No;
use crate::signin::lock::{self, Why};
use crate::signin::provider::{Kind, Provider};

/// The company, at the start of a sentence.
fn company(managed: &Managed) -> &str {
    let name = managed.only("org.name").as_str();
    name.unwrap_or("Your company")
}

/// Why nothing starts.
pub fn locked(why: Why, managed: &Managed) -> String {
    let who = company(managed);
    match why {
        Why::Nobody => format!("{who} asks you to sign in first: run mesa sign-in"),
        Why::Changed => format!("{who} changed how you sign in: run mesa sign-in"),
        Why::Company => {
            format!("{who} does not list the company of the account you signed in with: run mesa sign-in with your work account")
        }
        Why::ClockMovedBack => {
            "this Mac's clock was moved back: set it right and go online, then run mesa sign-in status --check".into()
        }
        Why::GraceOver => {
            let hours = lock::grace(managed) / 3_600_000;
            format!("Mesa could not check your sign-in for {hours} hours: go online, then run mesa sign-in status --check")
        }
        Why::Unread => {
            "the Keychain did not give Mesa your sign-in: unlock it and try again".into()
        }
    }
}

/// The answer to a sign-in that kept nobody.
pub fn refused(no: &No, provider: &Provider, managed: &Managed) -> Failure {
    let name = match provider.kind {
        Kind::Other => "the sign-in service",
        _ => provider.name(),
    };
    let who = company(managed);
    let code = no.code();
    let why = match (no, code) {
        (No::NoAnswer(_), "offline") => {
            format!("{name} did not answer: check your connection and try again")
        }
        (No::NoAnswer(_), _) => {
            format!("{name} did not give an answer Mesa can use ({code}): try again later")
        }
        (_, "access_denied" | "consent_required") => {
            "you did not finish the sign-in: try again".into()
        }
        (_, "no_company") => "that is a personal account: sign in with your work account".into(),
        (
            No::Refused {
                about: Some(theirs),
                ..
            },
            "company",
        ) => {
            format!(
                "that account is of {theirs}, which {who} does not list (signIn.companies): sign in with your work account, or ask your IT team"
            )
        }
        (_, "admin_policy_enforced") => {
            format!(
                "your company's administrator blocks Mesa at {name}: ask your IT team to allow it"
            )
        }
        (_, "mac_clock") => {
            "this Mac's clock is more than 5 minutes off: set it right, then try again".into()
        }
        (_, "no_refresh_token") => {
            format!(
                "{name} gave Mesa nothing to renew the sign-in with: your IT team has to allow refresh tokens for Mesa there"
            )
        }
        (_, "scope") => format!(
            "{name} gave Mesa more than your name and address, so Mesa did not take it: ask your IT team"
        ),
        _ => format!(
            "the answer of {name} did not pass Mesa's checks ({code}): try again, and tell your IT team if it stays"
        ),
    };
    let failed = matches!(no, No::NoAnswer(_));
    let kind = if failed {
        "sign_in_failed"
    } else {
        "sign_in_refused"
    };
    let theirs = match no {
        No::Refused { about, .. } if code == "company" => about.as_deref(),
        _ => None,
    };
    Failure::new(kind, why).with(match theirs {
        Some(theirs) => json!({"reason": code, "company": theirs}),
        None => json!({"reason": code}),
    })
}
