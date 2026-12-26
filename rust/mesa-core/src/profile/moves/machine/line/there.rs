//! The machine of a move: one connection, on which each question is a call of `mesa machines arrive`.

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::cli::output::Failure;
use crate::machines::link::{self, Link};
use crate::machines::store::Machine;
use crate::profile::moves::item::Shelf;
use crate::profile::moves::machine::wire::{Ask, Seen};

pub(in crate::profile::moves::machine) struct There {
    link: Link,
    pub name: String,
}

/// How many prints are asked for at once: the answer comes when all are read.
const PRINTS: usize = 2000;

impl There {
    /// Refuses a machine with another version of Mesa: the two ends would not mean the same.
    pub fn open(machine: &Machine) -> Result<There, Failure> {
        let link = Link::open(machine)?;
        let here = &crate::cli::table::table().version;
        if link.version != *here {
            return Err(Failure::usage(format!(
                "this Mac has Mesa {here} and {0} has {1}: update both first (mesa --machine {0} update install)",
                machine.name, link.version
            )));
        }
        Ok(There {
            link,
            name: machine.name.clone(),
        })
    }

    /// The data `args` answer with `--json` there, `stdin` given to them.
    pub fn run(&mut self, args: &[&str], stdin: String) -> Result<Value, Failure> {
        // Each question can be asked twice, so a lost answer asks nothing of the person but to go on.
        let reply = self.link.ask(args, || stdin).map_err(|lost| {
            let message = format!(
                "The connection to {} ended. Do this again when it answers: it goes on where it stopped.",
                self.name
            );
            Failure::new(lost.code, message)
        })?;
        link::read(&reply.ok_or_else(|| link::replaced(&self.name))?)
    }

    pub fn ask<T: DeserializeOwned>(&mut self, ask: &Ask) -> Result<T, Failure> {
        let text = serde_json::to_string(ask).map_err(|e| Failure::internal(e.to_string()))?;
        let said = self.run(&["machines", "arrive"], text)?;
        serde_json::from_value(said).map_err(|e| {
            let message = format!("{} gave no answer Mesa can read: {e}", self.name);
            Failure::internal(message)
        })
    }

    /// What is there. `folders` are under the home folder, `id` the mark of the move that went before.
    pub fn look(&mut self, folders: Vec<String>, id: Option<String>) -> Result<Seen, Failure> {
        self.ask(&Ask::Look { folders, id })
    }

    /// Why a command for one bot or Automation was not done there, and whether that one is not there.
    pub fn refused(&mut self, args: &[&str]) -> Result<Option<(String, bool)>, Failure> {
        let (why, code) = match self.run(args, String::new()) {
            Ok(said) => {
                let mut items = said["items"].as_array().into_iter().flatten();
                let Some(bad) = items.find(|item| item["ok"] == false) else {
                    return Ok(None);
                };
                let why = bad["error"]["message"].as_str();
                let why = why.unwrap_or("Mesa there did not do it").to_owned();
                (why, bad["error"]["code"].clone())
            }
            Err(failure) if failure.code == "machine_refused" => {
                let code = failure.details.map(|d| d["code"].clone());
                (failure.message, code.unwrap_or_default())
            }
            Err(failure) => return Err(failure),
        };
        Ok(Some((link::plain(&why), code == "not_found")))
    }

    /// The print of each bot or Automation there without whether it is on.
    pub fn selves(&mut self, shelves: &[Shelf]) -> Result<Vec<Option<String>>, Failure> {
        self.ask(&Ask::Selves {
            shelves: shelves.to_vec(),
        })
    }

    /// The print of each of `shelves` there, in their order.
    pub fn prints(&mut self, shelves: &[Shelf]) -> Result<Vec<Option<String>>, Failure> {
        let mut all = Vec::with_capacity(shelves.len());
        for part in shelves.chunks(PRINTS) {
            let shelves = part.to_vec();
            let prints: Vec<Option<String>> = self.ask(&Ask::Prints { shelves })?;
            if prints.len() != part.len() {
                return Err(Failure::internal(format!("{} left out a print", self.name)));
            }
            all.extend(prints);
        }
        Ok(all)
    }
}
