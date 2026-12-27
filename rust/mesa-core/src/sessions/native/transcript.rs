//! A watch owns its readers. Its synchronous in-process commands (review responses and
//! chat) run on the push thread, so lend them the readers just for that call.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use crate::agents::reading::turns::{Reader, Turns};
use crate::sessions::host::live_chat::Journal;

#[derive(Default)]
pub(crate) struct Cache {
    // A chat can also read earlier conversations in its fork chain.
    native: Vec<(PathBuf, Reader)>,
    journal: Journal,
}

thread_local! {
    static PUSH: RefCell<Option<Cache>> = const { RefCell::new(None) };
}

impl Cache {
    pub fn during<R>(&mut self, read: impl FnOnce() -> R) -> R {
        let previous = PUSH.replace(Some(std::mem::take(self)));
        let result = read();
        *self = PUSH.replace(previous).unwrap_or_default();
        result
    }

    #[cfg(test)]
    pub fn bytes_read(&self) -> u64 {
        self.native
            .iter()
            .map(|(_, r)| r.tail.bytes_read)
            .sum::<u64>()
            + self.journal.tail.bytes_read
    }
}

pub(super) fn turns(file: &Path, agent: &str, bytes: u64) -> Option<Turns> {
    PUSH.with_borrow_mut(|cache| {
        let Some(cache) = cache else {
            return crate::agents::reading::turns::read_last(file, agent, bytes);
        };
        let readers = &mut cache.native;
        let mut reader = readers
            .iter()
            .position(|(p, _)| p == file)
            .map(|index| readers.remove(index).1)
            .unwrap_or_default();
        let result = reader.read(file, agent, bytes)?;
        if readers.len() == 4 {
            readers.remove(0);
        }
        readers.push((file.to_owned(), reader));
        Some(result)
    })
}

pub(super) fn journal<R>(read: impl FnOnce(&mut Journal) -> R) -> R {
    PUSH.with_borrow_mut(|cache| match cache {
        Some(cache) => read(&mut cache.journal),
        None => read(&mut Journal::default()),
    })
}
