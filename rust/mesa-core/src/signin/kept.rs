//! The sign-in as this Mac keeps it: one item in the login Keychain and nowhere else, for every profile.
//! It holds the refresh token, the person, and the times the grace is counted from. The access token is
//! dropped.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::shared::keychain;
use crate::signin::clock::Now;

const SERVICE: &str = "mesa.sign-in";
const ACCOUNT: &str = "company";

/// Who signed in, from a token that passed every check.
#[derive(Clone, Serialize, Deserialize)]
pub struct Person {
    pub iss: String,
    /// Google's `hd`, Microsoft's `tid`, elsewhere the issuer.
    pub company: String,
    /// `sub`, and at Microsoft `oid`.
    pub id: String,
    pub nonce: String,
    /// To show, never to tell people apart by.
    pub email: Option<String>,
    pub name: Option<String>,
}

impl Person {
    /// The person as a record names them.
    pub fn stamp(&self) -> String {
        format!("{}#{}", self.iss, self.id)
    }
}

/// It has no `Debug`, as it holds a token.
#[derive(Clone, Serialize, Deserialize)]
pub struct Kept {
    pub person: Person,
    /// The client it was made with.
    pub client: String,
    pub refresh: String,
    /// When every check last passed: by the Mac's clock, and by the time since its start.
    pub checked: i64,
    pub up: i64,
    pub boot: String,
    /// The latest time this Mac's clock was seen to show.
    pub seen: i64,
    /// When a renewal was last tried, and the code of why it failed.
    pub tried: i64,
    pub failed: Option<String>,
}

impl Kept {
    /// `person`, checked `now`.
    pub fn new(person: Person, client: String, refresh: String, now: &Now) -> Kept {
        Kept {
            person,
            client,
            refresh,
            checked: now.wall,
            up: now.up,
            boot: now.boot.clone(),
            seen: now.wall,
            tried: now.wall,
            failed: None,
        }
    }
}

/// What was read last, for a process that asks again at once.
static LAST: Mutex<Option<(Instant, Option<Kept>)>> = Mutex::new(None);

fn remember(kept: Option<Kept>) {
    if let Ok(mut last) = LAST.lock() {
        *last = Some((Instant::now(), kept));
    }
}

/// The sign-in, none when nobody is signed in or what is kept does not read. An error is a Keychain
/// that did not answer, which says nothing of whether somebody is.
pub fn read() -> Result<Option<Kept>, String> {
    let text = keychain::answered(keychain::get(SERVICE, ACCOUNT))?;
    let kept: Option<Kept> = text.and_then(|text| serde_json::from_str(&text).ok());
    // The latest time seen is never before the last check.
    let kept = kept.filter(|kept| kept.seen >= kept.checked);
    remember(kept.clone());
    Ok(kept)
}

/// `read`, or what this process read in the last ten seconds.
pub fn read_soon() -> Result<Option<Kept>, String> {
    if let Ok(last) = LAST.lock()
        && let Some((at, kept)) = &*last
        && at.elapsed() < Duration::from_secs(10)
    {
        return Ok(kept.clone());
    }
    // Under the lock, as a write takes the item away for a moment.
    locked(read).unwrap_or_else(|| Err(BUSY.into()))
}

/// Call it under `locked`.
pub fn write(kept: &Kept) -> Result<(), String> {
    let value = serde_json::to_value(kept).map_err(|e| e.to_string())?;
    let text = crate::sources::connection::ascii_json(&value);
    keychain::answered(keychain::set(SERVICE, ACCOUNT, &text))?;
    remember(Some(kept.clone()));
    Ok(())
}

/// False when there was none. Call it under `locked`.
pub fn remove() -> Result<bool, String> {
    let removed = keychain::answered(keychain::delete(SERVICE, ACCOUNT))?;
    remember(None);
    Ok(removed)
}

pub const BUSY: &str = "another mesa holds the sign-in";

/// `f` while no other mesa reads or changes the sign-in; none when another held it for too long. Never
/// held while the provider is asked.
pub fn locked<R>(f: impl FnOnce() -> R) -> Option<R> {
    crate::shared::state::locked(&file("sign-in"), f)
}

/// A file of the sign-in in ~/.mesa, whose folder may not be there before the first profile.
pub fn file(name: &str) -> PathBuf {
    let folder = PathBuf::from(crate::profile::context::home()).join(".mesa");
    if !folder.is_dir() {
        use std::os::unix::fs::DirBuilderExt;
        let _ = std::fs::DirBuilder::new().mode(0o700).create(&folder);
    }
    folder.join(name)
}
