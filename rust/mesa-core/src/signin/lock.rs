//! Whether work may start: with a sign-in required, only while somebody of an allowed company is signed
//! in and the last check is not older than the grace time.

use std::cell::RefCell;

use serde_json::json;

use crate::audit::event::{self, Event};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::managed::Managed;
use crate::signin::clock::{Now, SKEW, now};
use crate::signin::kept::{self, Kept};
use crate::signin::provider::{self, Provider};
use crate::signin::words;

/// The code of what is refused until somebody signs in.
pub const LOCKED: &str = "sign_in_required";

const HOUR: i64 = 60 * 60 * 1000;

/// Why a sign-in lets no work start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    Nobody,
    /// It is of another provider or client than the company names now.
    Changed,
    Company,
    ClockMovedBack,
    GraceOver,
    /// The Keychain did not answer.
    Unread,
}

impl Why {
    pub fn code(self) -> &'static str {
        match self {
            Why::Nobody => "nobody",
            Why::Changed => "provider_changed",
            Why::Company => "company",
            Why::ClockMovedBack => "clock_moved_back",
            Why::GraceOver => "grace_over",
            Why::Unread => "keychain",
        }
    }
}

pub fn required(managed: &Managed) -> bool {
    managed.only("signIn.required") == true
}

/// How long a Mac may be offline.
pub fn grace(managed: &Managed) -> i64 {
    let hours = managed.only("signIn.offlineGraceHours").as_f64();
    (hours.unwrap_or(72.0) * HOUR as f64) as i64
}

/// The milliseconds `kept` is still good for without a check, or why it is not good.
pub fn left(provider: &Provider, kept: &Kept, grace: i64, now: &Now) -> Result<i64, Why> {
    if !provider.is_of(kept) {
        return Err(Why::Changed);
    }
    if !provider.allows(&kept.person.company) {
        return Err(Why::Company);
    }
    if now.wall + SKEW < kept.seen {
        return Err(Why::ClockMovedBack);
    }
    let mut gone = now.wall.max(kept.seen) - kept.checked;
    // Within one start of the Mac, a clock nobody can set.
    if !now.boot.is_empty() && now.boot == kept.boot {
        gone = gone.max(now.up - kept.up);
    }
    match gone < grace {
        true => Ok(grace - gone),
        false => Err(Why::GraceOver),
    }
}

/// How the sign-in stands, with what is kept of it.
pub fn standing(provider: &Provider, managed: &Managed) -> (Option<Kept>, Result<i64, Why>) {
    match kept::read_soon() {
        Err(_) => (None, Err(Why::Unread)),
        Ok(None) => (None, Err(Why::Nobody)),
        Ok(Some(kept)) => {
            let left = left(provider, &kept, grace(managed), &now());
            (Some(kept), left)
        }
    }
}

thread_local! {
    /// Why this command was refused, for the Audit log.
    static REFUSED: RefCell<Option<&'static str>> = const { RefCell::new(None) };
}

/// Refuses work while the company requires a sign-in and there is none that holds. It asks nobody but
/// this Mac: `renew::before_work` asks the provider first.
pub fn allows(managed: &Managed) -> Result<(), Failure> {
    if !required(managed) {
        return Ok(());
    }
    // The managed config is invalid when it requires a sign-in and names no provider.
    let why = match provider::of(managed) {
        Some(provider) => standing(&provider, managed).1.err(),
        None => Some(Why::Nobody),
    };
    let Some(why) = why else {
        return Ok(());
    };
    REFUSED.with(|refused| *refused.borrow_mut() = Some(why.code()));
    let details = json!({"reason": why.code(), "safeNoSend": true});
    Err(Failure::new(LOCKED, words::locked(why, managed)).with(details))
}

/// `allows` for one that has not read the managed config: nothing is sent or started while that cannot
/// be used either.
pub fn may_work() -> Result<(), Failure> {
    crate::profile::managed::current()?.map_or(Ok(()), |managed| allows(&managed))
}

/// Keeps in the Audit log that `call` was refused for want of a sign-in.
pub fn tell(call: &Call) {
    let refused = REFUSED.with(|refused| refused.borrow_mut().take());
    if let Some(reason) = refused {
        let event = Event {
            action: "signin.locked",
            target: Some(&call.name),
            result: "refused",
            reason: Some(reason),
            ..Event::default()
        };
        event::note(call, event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signin::kept::Person;
    use crate::signin::provider::Kind;

    fn provider(companies: &[&str]) -> Provider {
        Provider {
            kind: Kind::Google,
            issuer: "https://accounts.google.com".into(),
            client: Some("mesa".into()),
            secret: None,
            companies: companies.iter().map(|c| (*c).to_owned()).collect(),
            port: 0,
        }
    }

    fn at(hours: i64, up: i64, boot: &str) -> Now {
        Now {
            wall: 1_800_000_000_000 + hours * HOUR,
            up: up * HOUR,
            boot: boot.into(),
        }
    }

    fn kept() -> Kept {
        let person = Person {
            iss: "https://accounts.google.com".into(),
            company: "larkfield.example".into(),
            id: "person-1".into(),
            nonce: "n".into(),
            email: None,
            name: None,
        };
        Kept::new(person, "mesa".into(), "token".into(), &at(0, 10, "a"))
    }

    #[test]
    fn the_grace_is_counted_from_the_last_check_whatever_the_clock_is_set_to() {
        let ours = provider(&["larkfield.example"]);
        let left = |kept: &Kept, now: Now| left(&ours, kept, 72 * HOUR, &now);
        let mut kept = kept();
        assert_eq!(left(&kept, at(1, 11, "a")), Ok(71 * HOUR));
        assert_eq!(left(&kept, at(73, 83, "a")), Err(Why::GraceOver));
        // Another start of the Mac: its clock alone.
        assert_eq!(left(&kept, at(71, 0, "b")), Ok(HOUR));
        assert_eq!(left(&kept, at(72, 0, "b")), Err(Why::GraceOver));
        // The clock held still, with no restart.
        assert_eq!(left(&kept, at(0, 83, "a")), Err(Why::GraceOver));
        // Moved back after it was seen 71 hours on, also over a restart; then put right.
        kept.seen = at(71, 0, "a").wall;
        assert_eq!(left(&kept, at(1, 81, "a")), Err(Why::ClockMovedBack));
        assert_eq!(left(&kept, at(1, 0, "b")), Err(Why::ClockMovedBack));
        assert_eq!(left(&kept, at(71, 81, "a")), Ok(HOUR));
        // Less than the skew back gives no time back.
        let mut near = at(71, 0, "b");
        near.wall -= SKEW;
        assert_eq!(left(&kept, near), Ok(HOUR));
    }

    #[test]
    fn a_sign_in_of_another_company_or_client_is_none() {
        let now = at(1, 11, "a");
        let of = |provider: &Provider| left(provider, &kept(), 72 * HOUR, &now);
        assert_eq!(of(&provider(&["other.example"])), Err(Why::Company));
        assert_eq!(of(&provider(&[])), Err(Why::Company));
        let mut client = provider(&["larkfield.example"]);
        client.client = Some("theirs".into());
        assert_eq!(of(&client), Err(Why::Changed));
        client.client = None;
        assert_eq!(of(&client), Err(Why::Changed));
    }
}
