//! The lines a caller of `mesa serve` sends, and when it was last heard.

use std::io::{BufRead, BufReader, Read};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Notes when `input` last gave something.
pub struct Heard<R> {
    pub input: R,
    pub last: Arc<Mutex<Instant>>,
}

impl<R: Read> Read for Heard<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.input.read(buf)?;
        if let Ok(mut last) = self.last.lock() {
            *last = Instant::now();
        }
        Ok(read)
    }
}

/// Lines as node's readline gives them (`crlfDelay: Infinity`): ended by `\n`, `\r\n` or a
/// lone `\r`, the last one without an end too, each decoded as UTF-8 with replacements.
pub struct Lines<R: Read> {
    input: BufReader<R>,
    /// Whether the last line ended in `\r`, so a `\n` next ends nothing.
    after_cr: bool,
    /// The bytes read so far.
    pub read: usize,
}

impl<R: Read> Lines<R> {
    pub fn new(input: R) -> Self {
        Lines {
            input: BufReader::new(input),
            after_cr: false,
            read: 0,
        }
    }

    pub fn next_line(&mut self) -> Option<String> {
        let mut line = Vec::new();
        loop {
            let buf = match self.input.fill_buf() {
                Ok(buf) => buf,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => &[],
            };
            if buf.is_empty() {
                return (!line.is_empty()).then(|| String::from_utf8_lossy(&line).into_owned());
            }
            let mut used = 0;
            let mut ended = false;
            for &b in buf {
                used += 1;
                if std::mem::take(&mut self.after_cr) && b == b'\n' {
                    continue;
                }
                match b {
                    b'\n' => {
                        ended = true;
                        break;
                    }
                    b'\r' => {
                        self.after_cr = true;
                        ended = true;
                        break;
                    }
                    b => line.push(b),
                }
            }
            self.input.consume(used);
            self.read += used;
            if ended {
                return Some(String::from_utf8_lossy(&line).into_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_end_as_readline_ends_them() {
        let mut lines = Lines::new(&b"a\r\nb\rc\n\nd\r\re"[..]);
        let all: Vec<String> = std::iter::from_fn(|| lines.next_line()).collect();
        assert_eq!(all, ["a", "b", "c", "", "d", "", "e"]);
    }
}
