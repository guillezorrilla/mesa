//! What the person chose for their bucket, each value checked before it goes anywhere: these are the
//! only words of theirs that reach a command.

use serde_json::{Value, json};

use super::places;
use super::provider::Provider;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::share::bucket::{MAX_DAYS, is_prefix};
use crate::sessions::share::own;

/// What is to be made.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Make {
    New,
    /// A key, and the rules it has none of, for a bucket that is there.
    Have,
    Rule,
    Key,
}

impl Make {
    pub(super) fn word(self) -> &'static str {
        match self {
            Make::New => "new",
            Make::Have => "have",
            Make::Rule => "rule",
            Make::Key => "key",
        }
    }
}

pub(super) struct Choice {
    pub provider: Provider,
    pub make: Make,
    pub bucket: String,
    /// A region's id; empty where the bucket already has one, and at Backblaze.
    pub place: String,
    /// Without its last slash.
    pub folder: String,
    /// None keeps old files.
    pub days: Option<u64>,
    pub key: String,
}

const DAYS: u64 = MAX_DAYS + 1;
const MOST_DAYS: u64 = 365;

fn bad(field: &str, message: impl Into<String>) -> Failure {
    Failure::usage(message).with(json!({"reason": "option", "field": field}))
}

/// Six letters and digits nobody else has.
pub(super) fn some_letters() -> Result<String, Failure> {
    let mut letters = String::new();
    while letters.len() < 6 {
        let id = crate::sessions::share::seal::new_id()?.to_ascii_lowercase();
        letters.extend(id.chars().filter(char::is_ascii_alphanumeric));
    }
    Ok(letters[..6].to_owned())
}

/// A key's name every provider takes: a service account's is the strictest.
fn is_key(text: &str) -> bool {
    let known = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    (6..=30).contains(&text.len())
        && text.bytes().all(known)
        && text.as_bytes()[0].is_ascii_lowercase()
        && !text.ends_with('-')
}

impl Choice {
    /// What `call`'s flags say, with a good value for each it leaves out.
    pub(super) fn of(call: &Call) -> Result<Choice, Failure> {
        let provider = Provider::named(call.arg("provider"))?;
        let flag = |name: &str| call.values.value(name);
        let make = match (call.values.given("have"), flag("only")) {
            (false, None) => Make::New,
            (true, None) => Make::Have,
            (_, Some("rule")) => Make::Rule,
            (_, Some("key")) => Make::Key,
            _ => return Err(bad("only", "--only is rule or key")),
        };
        let new = make == Make::New;
        let bucket = match flag("bucket") {
            Some(name) => name.to_owned(),
            None if new => format!("mesa-shares-{}", some_letters()?),
            None => return Err(bad("bucket", "say which bucket: its name")),
        };
        if let Some(why) = provider.refuses(&bucket, new) {
            return Err(bad("bucket", why));
        }
        let place = match flag("place") {
            Some(id) if places::known(provider, id) => id.to_owned(),
            Some(_) => return Err(bad("place", "that is not a place this provider has")),
            None if new || provider == Provider::R2 => {
                let near = places::nearest(provider);
                near.first().map_or("", |p| p.0).to_owned()
            }
            None => String::new(),
        };
        let folder = flag("folder")
            .unwrap_or(own::PREFIX)
            .trim_end_matches('/')
            .to_owned();
        if folder.len() > 60 || !is_prefix(&format!("{folder}/")) {
            let message = "A folder is letters, digits, dots, _ and dashes, such as mesa-shares.";
            return Err(bad("folder", message));
        }
        let days = match flag("days").map(str::parse::<u64>) {
            _ if call.values.given("no-delete") && make != Make::Rule => None,
            None => Some(DAYS),
            Some(Ok(days)) if (DAYS..=MOST_DAYS).contains(&days) => Some(days),
            Some(_) => {
                let message = format!(
                    "Choose {DAYS} to {MOST_DAYS} days: a link can last {MAX_DAYS}, and its file must still be there."
                );
                return Err(bad("days", message));
            }
        };
        let key = flag("key").unwrap_or("mesa-shares").to_owned();
        if !is_key(&key) {
            let message = "A key's name is 6 to 30 small letters, digits and dashes, and starts with a letter.";
            return Err(bad("key", message));
        }
        Ok(Choice {
            provider,
            make,
            bucket,
            place,
            folder,
            days,
            key,
        })
    }

    pub(super) fn place_name(&self) -> String {
        places::name(self.provider, &self.place)
    }

    pub(super) fn value(&self) -> Value {
        json!({"bucket": self.bucket, "place": self.place, "placeName": self.place_name(),
            "folder": self.folder, "days": self.days, "key": self.key})
    }
}
