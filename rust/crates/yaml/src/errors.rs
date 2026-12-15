//! errors.ts and parse/line-counter.ts: a parse error, its code and where it is.

#![forbid(unsafe_code)]

#[derive(Clone, Debug, PartialEq)]
pub struct YamlError {
    pub code: &'static str,
    pub pos: [usize; 2],
    pub message: String,
    /// The message as UTF-16 units where it holds a lone surrogate (an escape quoted through a
    /// surrogate pair), which `message` shows as U+FFFD.
    pub units: Option<Vec<u16>>,
    pub warning: bool,
    /// `linePos`: the one-based line and column of `pos[0]` and `pos[1]`, columns in UTF-16 units.
    pub line_pos: Option<[LinePos; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinePos {
    pub line: usize,
    pub col: usize,
}

/// `LineCounter.linePos(offset)`: a binary search over `line_starts` as yaml recorded them.
pub fn line_pos(line_starts: &[usize], offset: usize) -> LinePos {
    let (mut low, mut high) = (0, line_starts.len());
    while low < high {
        let mid = (low + high) >> 1;
        if line_starts[mid] < offset {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    if line_starts.get(low) == Some(&offset) {
        return LinePos {
            line: low + 1,
            col: 1,
        };
    }
    if low == 0 {
        return LinePos {
            line: 0,
            col: offset,
        };
    }
    LinePos {
        line: low,
        col: offset - line_starts[low - 1] + 1,
    }
}
