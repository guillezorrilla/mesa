//! Which of this person's bots came from the Company library, and from what text: `library-bots.json` in the
//! profile, outside `library/`, which leaving a library removes.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::bots::parts::Parts;
use crate::library::host::merges::Stands;
use crate::library::place::Version;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Link {
    /// The bot's id here, which a new name keeps.
    pub bot: String,
    /// The library it came from, by its first version.
    pub start: String,
    /// Its name in the library.
    pub item: String,
    /// The library's parts this bot has answered: what is new is what differs from them.
    pub base: Parts,
    /// The parts as they were here right after each was taken: what differs from them the person changed.
    pub placed: Parts,
    /// The rules' names here, by their names in the library.
    pub rules: BTreeMap<String, String>,
    /// The library's text at the last look, by git's name for it.
    pub seen: String,
    /// The number of the proposal it was sent as, and how that stood at the last look.
    pub sent: Option<u64>,
    pub stands: Option<Stands>,
    /// A person's own bot, proposed and not in the library yet; `base` is what was sent.
    pub proposed: bool,
    pub news: Option<News>,
    /// Whether the company took it out of the library: it is the person's own from then on.
    pub gone: bool,
    /// Why the last improvement could not be put in.
    pub problem: Option<String>,
}

/// What an improvement changed by itself, until the person has seen it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct News {
    pub version: Version,
    pub at: String,
    /// The parts, in words.
    pub changed: Vec<String>,
}

fn file(call: &Call) -> PathBuf {
    PathBuf::from(crate::profile::context::path_of(call, "root")).join("library-bots.json")
}

fn read(call: &Call) -> Result<Vec<Link>, Failure> {
    let file = file(call);
    let unread = || {
        Failure::new(
            "invalid_config",
            format!("{} does not read", file.display()),
        )
    };
    match std::fs::read(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(_) => Err(unread()),
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| unread()),
    }
}

/// The ones of the library that starts at `start`.
pub fn all(call: &Call, start: &str) -> Result<Vec<Link>, Failure> {
    let mut links = read(call)?;
    links.retain(|link| link.start == start);
    Ok(links)
}

pub fn find(call: &Call, start: &str, bot: &str) -> Result<Option<Link>, Failure> {
    Ok(all(call, start)?.into_iter().find(|link| link.bot == bot))
}

fn update(call: &Call, change: impl FnOnce(&mut Vec<Link>)) -> Result<(), Failure> {
    let file = file(call);
    crate::shared::locked::with_file_lock(&file, || {
        let mut links = read(call)?;
        change(&mut links);
        let text = serde_json::to_string_pretty(&links).unwrap_or_default();
        crate::shared::state::written(&file, format!("{text}\n").as_bytes(), 0o600)
    })?
}

pub fn save(call: &Call, link: &Link) -> Result<(), Failure> {
    update(call, |links| {
        links.retain(|l| (&l.bot, &l.start) != (&link.bot, &link.start));
        links.push(link.clone());
    })
}

/// `link`, as it was read before the host was asked, kept as sent as the proposal `number`: only that goes
/// onto the one there now, which its person may have answered since. `new` says it had none to answer.
pub fn sent(call: &Call, link: Link, new: bool, number: u64) -> Result<(), Failure> {
    let link = Link {
        sent: Some(number),
        stands: None,
        ..link
    };
    update(call, |links| {
        let same = |l: &&mut Link| (&l.bot, &l.start) == (&link.bot, &link.start);
        match links.iter_mut().find(same) {
            Some(now) if new && now.gone => *now = link,
            Some(now) => {
                (now.sent, now.stands) = (link.sent, None);
                if now.proposed && link.proposed {
                    (now.base, now.placed) = (link.base, link.placed);
                }
            }
            None if new => links.push(link),
            // Its person let go of it meanwhile.
            None => {}
        }
    })
}

/// `change` made to `link` as it is now, as its person may have answered since it was read; it goes when
/// `change` says no. False when it went, or its bot was sent again.
pub fn stood(
    call: &Call,
    link: &Link,
    change: impl FnOnce(&mut Link) -> bool,
) -> Result<bool, Failure> {
    let mut there = false;
    update(call, |links| {
        let same = |l: &Link| (&l.bot, &l.start, l.sent) == (&link.bot, &link.start, link.sent);
        if let Some(at) = links.iter().position(same) {
            there = true;
            if !change(&mut links[at]) {
                links.remove(at);
            }
        }
    })?;
    Ok(there)
}

pub fn drop(call: &Call, link: &Link) -> Result<(), Failure> {
    update(call, |links| {
        links.retain(|l| (&l.bot, &l.start) != (&link.bot, &link.start));
    })
}
