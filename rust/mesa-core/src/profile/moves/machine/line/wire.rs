//! What the Mac asks of the machine in a move, as JSON on the stdin of `mesa machines arrive`: no name of
//! a file or a project is ever an argument or part of a command. Both ends are the same version.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::profile::moves::item::Shelf;
use crate::profile::moves::key::Key;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "do")]
pub(in crate::profile::moves::machine) enum Ask {
    /// What is there. `folders` are under the home folder. `id` is the one of a move that went before.
    Look {
        folders: Vec<String>,
        id: Option<String>,
    },
    /// The print of each shelf, null for an empty one.
    Prints {
        shelves: Vec<Shelf>,
    },
    /// The print of each bot or Automation without whether it is on, null when it is not there.
    Selves {
        shelves: Vec<Shelf>,
    },
    /// The records that are about to arrive stay out of the Audit log there, and the profile keeps the `id`
    /// of the move.
    Hold {
        id: String,
        sessions: BTreeMap<String, String>,
        receipts: bool,
    },
    /// A part of a file too large for one line, kept aside as `name` until it is placed.
    Part {
        name: String,
        first: bool,
        data: String,
    },
    /// How much of the file `name` is aside already, as `Held`; null when nothing is.
    Held {
        name: String,
    },
    Place {
        items: Vec<Sent>,
    },
    /// All of it is there: it is flushed to the disk, and the log says which projects came.
    Settle {
        projects: Vec<String>,
    },
    Remove(Gone),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::profile::moves::machine) struct Sent {
    pub shelf: Shelf,
    /// The print it has once it is there.
    pub becomes: String,
    /// The prints of the copies it may take the place of.
    #[serde(default)]
    pub over: Vec<String>,
    /// The bytes in base64; none for a link, a folder, and what came in parts.
    #[serde(default)]
    pub data: Option<String>,
    #[serde(default)]
    pub part: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(in crate::profile::moves::machine) struct Held {
    pub size: u64,
    pub print: String,
}

/// A unit to remove: all of it while it is as it came, else nothing.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::profile::moves::machine) struct Gone {
    pub unit: Key,
    /// With the prints each can have as it came: another of a copy that was cut off.
    pub items: Vec<(Shelf, Vec<String>)>,
    /// Its own folders under the home folder: a file in one that did not come keeps the unit there.
    pub folders: Vec<String>,
    /// Each file by itself, as notes are.
    pub each: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::profile::moves::machine) struct Left {
    /// What changed there, of a unit whose items go each by itself.
    #[serde(default)]
    pub stays: Vec<Shelf>,
    /// Whether anything went.
    pub removed: bool,
    /// Why the unit stays.
    pub why: Option<String>,
}

/// The answer to `Look`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::profile::moves::machine) struct Seen {
    pub home: String,
    pub root: String,
    /// None when the profile is not there yet.
    pub vault: Option<String>,
    /// The profile there is the one that the move asked about went to.
    pub came: bool,
    /// Nobody used that vault yet.
    pub unused: bool,
    /// The files of its layout that are as they were made, with their prints: a note of the Mac may replace
    /// those.
    pub as_made: BTreeMap<String, String>,
    /// Bytes this user can still write under the home folder.
    pub free: u64,
    /// The ones of the folders asked for that have something in them.
    pub there: Vec<String>,
    /// The worktrees of the repositories in them, `<folder>/.git/worktrees/<name>`, and what each is on:
    /// `ref: refs/heads/tide`.
    pub worktrees: BTreeMap<String, String>,
    /// `{name, path}` of each project.
    pub projects: Vec<Value>,
    pub tasks: BTreeMap<String, Value>,
    /// What the profile is signed in to.
    pub signed_in: Vec<String>,
}
