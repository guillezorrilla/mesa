//! The hourly check: while the Mac is online the refresh token gets a new ID token, which has to pass every
//! check again and name the same person.

use serde_json::json;

use crate::audit::event::{self, Event};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::managed::Managed;
use crate::signin::clock::{Now, now};
use crate::signin::exchange::{self, Got, No};
use crate::signin::kept::{self, Kept, Person};
use crate::signin::lock::{self, Why};
use crate::signin::provider::{self, Provider};
use crate::signin::token;

const MINUTE: i64 = 60 * 1000;
/// The life of an ID token.
const EVERY: i64 = 60 * MINUTE;

/// Refuses `call`, which starts work, unless the sign-in the company requires holds; asked of the
/// provider first when the last check is old.
pub fn before_work(call: &Call, managed: &Managed) -> Result<(), Failure> {
    if lock::required(managed) {
        keep(call, managed, false);
    }
    lock::allows(managed)
}

/// Whether `kept` is to be checked now. One that is tried just now is left to the mesa that does it, as
/// a refresh token may be good for one use alone.
fn due(kept: &Kept, standing: &Result<i64, Why>, now: &Now) -> bool {
    let age = now.wall - kept.checked;
    let old = !(0..EVERY).contains(&age);
    let pause = match standing {
        Ok(_) => 5 * MINUTE,
        Err(_) => MINUTE / 2,
    };
    let tried = (0..pause).contains(&(now.wall - kept.tried));
    (old || standing.is_err()) && !tried
}

/// Checks the sign-in when that is due, or at once when `asked`, and keeps the latest time this Mac's
/// clock showed.
pub fn keep(call: &Call, managed: &Managed, asked: bool) {
    let Some(provider) = provider::of(managed) else {
        return;
    };
    let Ok(client) = provider.usable() else {
        return;
    };
    // Marked before the provider is asked, and the lock given back meanwhile.
    let begun = kept::locked(|| {
        let mut kept = kept::read().ok()??;
        let now = now();
        let standing = lock::left(&provider, &kept, lock::grace(managed), &now);
        if standing == Err(Why::Changed) {
            return None;
        }
        let begins = asked || due(&kept, &standing, &now);
        if begins {
            kept.tried = now.wall;
        }
        let later = now.wall - kept.seen >= MINUTE;
        if later {
            kept.seen = now.wall;
        }
        if begins || later {
            kept::write(&kept).ok()?;
        }
        begins.then_some(kept)
    });
    let Some(kept) = begun.flatten() else {
        return;
    };
    let checked = check(&provider, client, &kept);
    let ended = kept::locked(|| {
        let mut now_kept = kept::read().ok()??;
        // Signed out, or in again, meanwhile.
        if now_kept.refresh != kept.refresh {
            return None;
        }
        match checked {
            Ok((person, refresh)) => {
                let refresh = refresh.unwrap_or(now_kept.refresh);
                let _ = kept::write(&Kept::new(person, now_kept.client, refresh, &now()));
                None
            }
            Err(no) if no.ends() => {
                // One that cannot be taken away must not go on as if nothing was said.
                if kept::remove().is_err() {
                    now_kept.checked = 0;
                    let _ = kept::write(&now_kept);
                }
                Some(no.code().to_owned())
            }
            Err(no) => {
                now_kept.failed = Some(no.code().to_owned());
                let _ = kept::write(&now_kept);
                None
            }
        }
    });
    if let Some(reason) = ended.flatten() {
        let event = Event {
            action: "signin.out",
            target: Some(&kept.person.stamp()),
            reason: Some(&reason),
            data: json!({"provider": provider.id(), "company": kept.person.company}),
            ..Event::default()
        };
        event::note(call, event);
    }
}

/// The person as the provider names them now, and a refresh token that takes the place of the old one.
fn check(provider: &Provider, client: &str, kept: &Kept) -> Got<(Person, Option<String>)> {
    let endpoints = exchange::endpoints(provider)?;
    let grant = [
        ("grant_type", "refresh_token"),
        ("refresh_token", kept.refresh.as_str()),
    ];
    let tokens = exchange::tokens(provider, client, &endpoints, &grant)?;
    let (was, seconds) = (&kept.person, now().wall / 1000);
    let mut person = token::verify(
        provider,
        client,
        &endpoints,
        &tokens.id_token,
        &was.nonce,
        true,
        seconds,
    )?;
    if (&person.iss, &person.id, &person.company) != (&was.iss, &was.id, &was.company) {
        return Err(No::refused("another_person"));
    }
    // A renewal may leave out what is only shown.
    person.email = person.email.or(was.email.clone());
    person.name = person.name.or(was.name.clone());
    Ok((person, tokens.refresh))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_is_due_each_hour_and_at_once_while_locked_but_not_twice_together() {
        let person = Person {
            iss: "i".into(),
            company: "c".into(),
            id: "p".into(),
            nonce: "n".into(),
            email: None,
            name: None,
        };
        let at = |minutes: i64| Now {
            wall: 1_800_000_000_000 + minutes * MINUTE,
            up: 0,
            boot: String::new(),
        };
        let mut kept = Kept::new(person, "m".into(), "t".into(), &at(0));
        let (open, locked) = (Ok(1), Err(Why::GraceOver));
        assert!(!due(&kept, &open, &at(59)));
        assert!(due(&kept, &open, &at(60)));
        // A clock before the last check.
        assert!(due(&kept, &open, &at(-10)));
        kept.tried = at(60).wall;
        assert!(!due(&kept, &open, &at(64)));
        assert!(due(&kept, &open, &at(65)));
        assert!(!due(&kept, &locked, &at(60)));
        assert!(due(&kept, &locked, &at(61)));
    }
}
