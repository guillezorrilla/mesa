//! The start and the end of a file that may be large, read without the rest.

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// lib/file-head.ts fileHead: the start of file as UTF-8, read in steps doubling from 32 KiB until
/// enough, the file's end, or limit bytes.
pub(crate) fn file_head(
    file: &Path,
    limit: usize,
    enough: impl Fn(&str) -> bool,
) -> std::io::Result<String> {
    let mut f = fs::File::open(file)?;
    let mut head: Vec<u8> = Vec::new();
    let mut step = 32 << 10;
    loop {
        let want = step.min(limit - head.len());
        let mut chunk = vec![0u8; want];
        let mut read = 0;
        while read < want {
            match f.read(&mut chunk[read..])? {
                0 => break,
                n => read += n,
            }
        }
        head.extend_from_slice(&chunk[..read]);
        let text = String::from_utf8_lossy(&head).into_owned();
        if read < want || head.len() >= limit || enough(&text) {
            return Ok(text);
        }
        step *= 2;
    }
}

/// lib/file-tail.ts lastMatchingLine: read on each line from the end of file (its last limit
/// bytes, a line cut there skipped) until one gives a value; None from read is unsure.
pub(crate) fn last_matching_line<T>(
    file: &Path,
    limit: Option<u64>,
    mut read: impl FnMut(&str) -> Option<Option<T>>,
) -> std::io::Result<Option<Option<T>>> {
    let mut f = fs::File::open(file)?;
    let size = f.metadata()?.len();
    let floor = limit.map_or(0, |l| size.saturating_sub(l));
    f.seek(SeekFrom::Start(floor))?;
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)?;
    bytes.truncate(usize::try_from(size - floor).unwrap_or(usize::MAX));
    let from = if floor > 0 {
        match bytes.iter().position(|b| *b == b'\n') {
            Some(cut) => cut + 1,
            None => return Ok(Some(None)),
        }
    } else {
        0
    };
    for line in bytes[from..].split(|b| *b == b'\n').rev() {
        match read(&String::from_utf8_lossy(line)) {
            None => return Ok(None),
            Some(Some(found)) => return Ok(Some(Some(found))),
            Some(None) => {}
        }
    }
    Ok(Some(None))
}
