//! A watch owns its readers. Its synchronous in-process commands (review responses and
//! chat) run on the push thread, so lend them the readers just for that call.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::agents::reading::turns::{Reader, Turns};
use crate::sessions::host::live_chat::Journal;

#[derive(Default)]
pub(crate) struct Cache {
    // A chat can also read earlier conversations in its fork chain.
    native: HashMap<PathBuf, Reader>,
    previous: HashMap<PathBuf, Reader>,
    journal: Journal,
}

thread_local! {
    static PUSH: RefCell<Option<Cache>> = const { RefCell::new(None) };
}

impl Cache {
    pub fn during<R>(&mut self, read: impl FnOnce() -> R) -> R {
        // Reuse every reader contributing to this page, even across a deep fork chain.
        self.previous = std::mem::take(&mut self.native);
        let previous = PUSH.replace(Some(std::mem::take(self)));
        let result = read();
        *self = PUSH.replace(previous).unwrap_or_default();
        self.previous.clear();
        result
    }

    #[cfg(test)]
    pub fn bytes_read(&self) -> u64 {
        self.native.values().map(|r| r.tail.bytes_read).sum::<u64>() + self.journal.tail.bytes_read
    }
}

pub(super) fn turns(file: &Path, agent: &str, bytes: u64) -> Option<Turns> {
    PUSH.with_borrow_mut(|cache| {
        let Some(cache) = cache else {
            return crate::agents::reading::turns::read_last(file, agent, bytes);
        };
        let reader = cache
            .native
            .entry(file.to_owned())
            .or_insert_with(|| cache.previous.remove(file).unwrap_or_default());
        reader.read(file, agent, bytes)
    })
}

pub(super) fn journal<R>(read: impl FnOnce(&mut Journal) -> R) -> R {
    PUSH.with_borrow_mut(|cache| match cache {
        Some(cache) => read(&mut cache.journal),
        None => read(&mut Journal::default()),
    })
}
