//! The items of a move on their way to the machine, in lines of a few megabytes.

use std::io::{Read, Seek};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

use serde_json::Value;
use sha2::{Digest, Sha256};

use super::progress::Progress;
use super::there::There;
use super::wire::{Ask, Held, Sent};
use super::{in_git, keys};
use crate::cli::output::Failure;
use crate::profile::moves::item::{Item, Shelf};
use crate::profile::moves::journal::{Journal, Kept};
use crate::profile::moves::shelves::files;
use crate::profile::moves::shelves::home::{FOLDER, LINK, RUNS};
use crate::profile::moves::side::Side;
use crate::shared::formats::base64url;

/// How much crosses in one line, and how many files.
const LINE: usize = 4 << 20;
const FILES: usize = 500;

/// Where the original of `item` is on this Mac.
pub(super) fn source(from: &Side, item: &Item) -> Result<PathBuf, Failure> {
    match &item.source {
        Some(path) => Ok(path.clone()),
        None => files::path(from, &item.shelf),
    }
}

pub(super) struct Sending<'a> {
    from: &'a Side,
    there: &'a mut There,
    journal: &'a mut Journal,
    line: Vec<Sent>,
    /// The bytes in `line`.
    full: usize,
    pub progress: &'a mut Progress,
}

impl<'a> Sending<'a> {
    pub fn new(
        from: &'a Side,
        there: &'a mut There,
        journal: &'a mut Journal,
        progress: &'a mut Progress,
    ) -> Sending<'a> {
        Sending {
            from,
            there,
            journal,
            line: Vec::new(),
            full: 0,
            progress,
        }
    }

    fn kept(&mut self, shelf: &Shelf) -> Option<&mut Kept> {
        // Sorted by shelf (copy.rs `note`).
        let at = self
            .journal
            .kept
            .binary_search_by(|k| k.shelf.cmp(shelf))
            .ok()?;
        self.journal.kept.get_mut(at)
    }

    pub fn item(&mut self, item: &Item) -> Result<(), Failure> {
        let Some(kept) = self.kept(&item.shelf) else {
            return Ok(());
        };
        let over = kept.over.clone();
        let mut sent = Sent {
            shelf: item.shelf.clone(),
            becomes: item.becomes.clone(),
            over,
            data: None,
            part: None,
        };
        let mut size = 0;
        if let Some(next) = &item.next {
            sent.data = Some(base64url::standard(next));
            size = next.len();
        } else if item.becomes != FOLDER && !item.becomes.starts_with(LINK) {
            let path = source(self.from, item)?;
            // A link that took the file's place meanwhile could lead anywhere; chats and projects have none.
            let flags = match item.shelf {
                Shelf::Home(_) => libc::O_NOFOLLOW,
                _ => 0,
            };
            let mut file = std::fs::OpenOptions::new();
            let Ok(mut file) = file.read(true).custom_flags(flags).open(&path) else {
                return self.gone(item);
            };
            let mut first = Vec::new();
            let read = |e: std::io::Error| {
                Failure::internal(format!("cannot read {}: {e}", path.display()))
            };
            file.by_ref()
                .take(LINE as u64)
                .read_to_end(&mut first)
                .map_err(read)?;
            size = first.len();
            let runs = match (&item.shelf, item.becomes.ends_with(RUNS)) {
                (Shelf::Home(_), true) => RUNS,
                _ => "",
            };
            let mut hash = Sha256::new_with_prefix(&first);
            std::io::copy(&mut file, &mut hash).map_err(read)?;
            let mut print = crate::shared::hash::hex(&hash.finalize()) + runs;
            // The check did not ask about what is in it now.
            if print != item.becomes
                && let Some(why) = keys::found(&path, "")
            {
                return Err(Failure::usage(format!(
                    "{} changed since the check, and {why}: do this again, and the check says so",
                    item.shelf.shown()
                )));
            }
            if size < LINE {
                sent.data = Some(base64url::standard(&first));
            } else {
                let name =
                    crate::shared::hash::sha256(item.shelf.shown().as_bytes())[..32].to_owned();
                print = self.parts(&name, &mut file, read)? + runs;
                sent.part = Some(name);
                // Its parts are counted already.
                size = 0;
            }
            if print != item.becomes {
                self.changed(item, &print)?;
                sent.becomes = print;
            }
        }
        self.full += size;
        self.line.push(sent);
        if self.full >= LINE || self.line.len() >= FILES {
            self.flush()?;
        }
        Ok(())
    }

    /// A file that is larger than a line, sent aside part by part; its print. What a run that was cut off
    /// left there is not sent again.
    fn parts(
        &mut self,
        name: &str,
        file: &mut std::fs::File,
        unread: impl Fn(std::io::Error) -> Failure,
    ) -> Result<String, Failure> {
        let held: Option<Held> = self.there.ask(&Ask::Held {
            name: name.to_owned(),
        })?;
        let mut hash = Sha256::new();
        let mut start = true;
        file.rewind().map_err(&unread)?;
        if let Some(held) = held {
            let mut same = Sha256::new();
            let read = std::io::copy(&mut file.by_ref().take(held.size), &mut same);
            let read = read.map_err(&unread)?;
            if read == held.size && crate::shared::hash::hex(&same.clone().finalize()) == held.print
            {
                (hash, start) = (same, false);
                self.progress.add(read);
            } else {
                file.rewind().map_err(&unread)?;
            }
        }
        let mut part = Vec::new();
        loop {
            part.clear();
            file.by_ref()
                .take(LINE as u64)
                .read_to_end(&mut part)
                .map_err(&unread)?;
            if part.is_empty() {
                break;
            }
            hash.update(&part);
            let ask = Ask::Part {
                name: name.to_owned(),
                first: start,
                data: base64url::standard(&part),
            };
            let _: Value = self.there.ask(&ask)?;
            self.progress.add(part.len() as u64);
            start = false;
        }
        Ok(crate::shared::hash::hex(&hash.finalize()))
    }

    /// The original changed since it was looked at: it goes as it is now, and the journal knows it before
    /// the machine does. A repository's own files are of one moment, so with those it starts again.
    fn changed(&mut self, item: &Item, print: &str) -> Result<(), Failure> {
        if history(&item.shelf) {
            return Err(files::changed(&item.shelf));
        }
        if let Some(kept) = self.kept(&item.shelf) {
            kept.over
                .push(std::mem::replace(&mut kept.becomes, print.to_owned()));
            print.clone_into(&mut kept.was);
        }
        self.journal.save(self.from)
    }

    /// The original was removed since it was looked at.
    fn gone(&mut self, item: &Item) -> Result<(), Failure> {
        if history(&item.shelf) || !matches!(item.shelf, Shelf::Home(_)) {
            return Err(files::changed(&item.shelf));
        }
        self.journal.kept.retain(|k| k.shelf != item.shelf);
        self.journal.save(self.from)
    }

    pub fn flush(&mut self) -> Result<(), Failure> {
        let items = std::mem::take(&mut self.line);
        if !items.is_empty() {
            let _: Value = self.there.ask(&Ask::Place { items })?;
        }
        self.progress.add(std::mem::take(&mut self.full) as u64);
        Ok(())
    }
}

/// Whether `shelf` is in a repository's own folder.
fn history(shelf: &Shelf) -> bool {
    in_git::split(shelf).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repositorys_own_files_are_told_from_the_others() {
        assert!(history(&Shelf::Home("a/.git/HEAD".into())));
        assert!(!history(&Shelf::Home("a/.gitignore".into())));
    }
}
