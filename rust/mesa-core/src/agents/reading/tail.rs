//! A JSONL snapshot ends at the open file's measured size. Keep unfinished bytes (even a
//! split UTF-8 character) for the next append, but let a whole JSON value at EOF show now.

use std::fs::{File, Metadata};
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

// Keep a bounded overlap spanning multiple recent replies, including a long final line.
const OVERLAP: usize = 16 * 1024;

#[derive(Default)]
pub(crate) struct Tail {
    path: PathBuf,
    agent: String,
    last: Option<Metadata>,
    window: u64,
    partial: Vec<u8>,
    skipping: bool,
    guard: Vec<u8>,
    #[cfg(test)]
    pub bytes_read: u64,
}

pub(crate) struct Update {
    pub reset: bool,
    pub start: u64,
    pub bytes: Vec<u8>,
    pub size: u64,
}

impl Tail {
    fn range(&mut self, file: &mut File, from: u64, to: u64) -> io::Result<Vec<u8>> {
        file.seek(SeekFrom::Start(from))?;
        let mut bytes = vec![0; (to - from) as usize];
        file.read_exact(&mut bytes)?;
        #[cfg(test)]
        {
            self.bytes_read += bytes.len() as u64;
        }
        Ok(bytes)
    }

    pub fn update(&mut self, path: &Path, agent: &str, window: u64) -> io::Result<Update> {
        let mut file = File::open(path)?;
        let meta = file.metadata()?;
        let size = meta.len();
        let previous = self.last.take();
        let mut resume = previous
            .filter(|old| {
                self.path == path
                    && self.agent == agent
                    && old.dev() == meta.dev()
                    && old.ino() == meta.ino()
                    && old.len() <= size
                    && old.len() >= size.saturating_sub(window)
                    && (window <= self.window || old.len() <= self.window)
                    && (old.len() < size || old.modified().ok() == meta.modified().ok())
            })
            .map(|old| old.len());
        // shortcut: check the recent overlap for in-place regrowth. Arbitrary
        // edits to earlier lines would need a change log from the writer.
        if let Some(at) = resume
            && at < size
            && self.range(&mut file, at - self.guard.len() as u64, at)? != self.guard
        {
            resume = None;
        }
        if resume.is_none() {
            self.path = path.to_owned();
            self.agent = agent.to_owned();
            self.window = window;
            self.partial.clear();
            self.guard.clear();
            self.skipping = false;
        }
        self.window = self.window.max(window);
        let from = resume.unwrap_or_else(|| size.saturating_sub(window));
        let append = self.range(&mut file, from, size)?;
        let n = append.len().min(OVERLAP);
        self.guard
            .drain(..self.guard.len().saturating_sub(OVERLAP - n));
        self.guard.extend_from_slice(&append[append.len() - n..]);
        self.last = Some(meta);
        let mut start = from - self.partial.len() as u64;
        let mut bytes = if self.partial.is_empty() {
            append
        } else {
            let mut bytes = std::mem::take(&mut self.partial);
            bytes.extend_from_slice(&append);
            bytes
        };
        // A tail starting after byte zero discards the first line, even on a line boundary.
        let floor = size.saturating_sub(self.window);
        if self.skipping || (floor > 0 && start <= floor) {
            let cut = floor.saturating_sub(start) as usize;
            let newline = bytes[cut..].iter().position(|b| *b == b'\n');
            self.skipping = newline.is_none();
            let skip = newline.map_or(bytes.len(), |i| cut + i + 1);
            start += skip as u64;
            bytes.drain(..skip);
        }
        let end = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1);
        self.partial = bytes.split_off(end);
        Ok(Update {
            reset: resume.is_none(),
            start,
            bytes,
            size,
        })
    }

    pub fn partial(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(&self.partial)
    }

    pub fn floor(&self) -> u64 {
        self.last
            .as_ref()
            .map_or(0, |m| m.len().saturating_sub(self.window))
    }
}
