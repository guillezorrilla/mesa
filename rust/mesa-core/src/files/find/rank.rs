//! The one matcher of file paths: how well what was typed fits a path, and the letters it took. The
//! letters must come in order; they count for more at the start of a name or a word, side by side,
//! and in the file's own name.

/// At the start of a path's segment.
const SEGMENT: i32 = 12;
/// At the start of a word, or at a camelCase hump.
const WORD: i32 = 8;
/// Right after the letter before it.
const JOINED: i32 = 9;
/// In the file's name, not in a folder's.
const NAME: i32 = 4;
/// All of the name, with or without its extension.
const WHOLE: i32 = 20;
/// Less than any path scores: this letter cannot end here.
const NONE: i32 = i32::MIN / 2;

pub struct Query {
    letters: Vec<char>,
}

/// What one path's scoring works in, kept from one path to the next.
#[derive(Default)]
pub struct Room {
    lower: Vec<char>,
    gains: Vec<i32>,
    /// The best score of the first `row + 1` letters with the last at `column`.
    cells: Vec<i32>,
}

fn lower(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    c.to_lowercase().next().unwrap_or(c)
}

impl Query {
    /// Spaces are left out: `file editor` is `fileeditor`.
    pub fn new(typed: &str) -> Query {
        let letters = typed.chars().filter(|c| !c.is_whitespace());
        Query {
            letters: letters.map(lower).collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.letters.is_empty()
    }

    /// How well `path` fits, none when it lacks a letter. All fit a query with none.
    pub fn score(&self, path: &str, room: &mut Room) -> Option<i32> {
        if self.letters.is_empty() {
            return Some(0);
        }
        if !self.within(path) {
            return None;
        }
        let (score, _) = self.fill(path, room)?;
        let name = path.rsplit('/').next().unwrap_or(path);
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        let whole = |word: &str| word.chars().map(lower).eq(self.letters.iter().copied());
        Some(score + if whole(name) || whole(stem) { WHOLE } else { 0 })
    }

    /// Where the letters are in `path`, as `[start, end)` in UTF-16 units.
    pub fn ranges(&self, path: &str) -> Vec<[usize; 2]> {
        let mut room = Room::default();
        let Some((_, end)) = (!self.letters.is_empty())
            .then(|| self.fill(path, &mut room))
            .flatten()
        else {
            return Vec::new();
        };
        let width = room.lower.len();
        let cell = |row: usize, column: usize| room.cells[row * width + column];
        let mut taken = vec![end];
        let mut at = end;
        for row in (1..self.letters.len()).rev() {
            let before = cell(row, at) - room.gains[at];
            let joined = cell(row - 1, at - 1);
            at = if joined > NONE && joined + JOINED == before {
                at - 1
            } else {
                (0..at - 1)
                    .rev()
                    .find(|&from| {
                        let score = cell(row - 1, from);
                        score > NONE && score - (at - from - 1) as i32 == before
                    })
                    .unwrap_or(at - 1)
            };
            taken.push(at);
        }
        taken.reverse();
        let mut ranges: Vec<[usize; 2]> = Vec::new();
        let (mut unit, mut next) = (0, taken.iter().peekable());
        for (index, c) in path.chars().enumerate() {
            let end = unit + c.len_utf16();
            if next.next_if(|&&at| at == index).is_some() {
                match ranges.last_mut() {
                    Some(last) if last[1] == unit => last[1] = end,
                    _ => ranges.push([unit, end]),
                }
            }
            unit = end;
        }
        ranges
    }

    /// Whether `path` has the letters in order: a quick no for most paths.
    fn within(&self, path: &str) -> bool {
        let mut letters = self.letters.iter();
        let Some(mut wanted) = letters.next() else {
            return true;
        };
        for c in path.chars() {
            if c == *wanted || lower(c) == *wanted {
                match letters.next() {
                    Some(next) => wanted = next,
                    None => return true,
                }
            }
        }
        false
    }

    /// The best score of all the letters in `path`, and where the last of them is.
    fn fill(&self, path: &str, room: &mut Room) -> Option<(i32, usize)> {
        room.read(path);
        let width = room.lower.len();
        room.cells.clear();
        room.cells.resize(width * self.letters.len(), NONE);
        for (row, letter) in self.letters.iter().enumerate() {
            let (above, here) = room.cells.split_at_mut(row * width);
            let above = above.get(row.saturating_sub(1) * width..).unwrap_or(&[]);
            // The best of the row above that ends before the last letter, less the letters between.
            let mut apart = NONE;
            for column in row..width {
                if row > 0 && column > 1 {
                    apart = apart.max(above[column - 2]).max(NONE + 1) - 1;
                }
                if room.lower[column] != *letter {
                    continue;
                }
                let before = match row {
                    0 => 0,
                    _ if above[column - 1] > NONE => apart.max(above[column - 1] + JOINED),
                    _ => apart,
                };
                if before > NONE {
                    here[column] = before + room.gains[column];
                }
            }
        }
        let last = &room.cells[(self.letters.len() - 1) * width..];
        let (column, score) = last.iter().enumerate().max_by_key(|(_, score)| **score)?;
        (*score > NONE).then_some((*score, column))
    }
}

impl Room {
    fn read(&mut self, path: &str) {
        self.lower.clear();
        self.gains.clear();
        let name = path.rfind('/').map_or(0, |at| at + 1);
        let mut before = '/';
        let mut chars = path.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            let after = chars.peek().map(|(_, c)| *c);
            let hump = c.is_uppercase()
                && (!before.is_uppercase() || after.is_some_and(char::is_lowercase));
            let place = match before {
                '/' => SEGMENT,
                _ if c != '/' && (hump || !before.is_alphanumeric()) => WORD,
                _ => 0,
            };
            self.gains.push(place + if at >= name { NAME } else { 0 });
            self.lower.push(lower(c));
            before = c;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Query, Room};

    /// `paths` in the order `typed` ranks them, without those it does not fit.
    fn ranked<'a>(typed: &str, paths: &[&'a str]) -> Vec<&'a str> {
        let (query, mut room) = (Query::new(typed), Room::default());
        let mut fit: Vec<_> = paths
            .iter()
            .filter_map(|path| Some((query.score(path, &mut room)?, *path)))
            .collect();
        fit.sort_by_key(|(score, _)| -score);
        fit.into_iter().map(|(_, path)| path).collect()
    }

    #[test]
    fn a_name_comes_before_a_folder_and_a_words_start_before_loose_letters() {
        assert_eq!(
            ranked("lamp", &["lamp/index.ts", "src/lamp.ts", "src/oak.ts"]),
            ["src/lamp.ts", "lamp/index.ts"]
        );
        assert_eq!(
            ranked("fe", &["src/safe.ts", "src/FileEditor.tsx"]),
            ["src/FileEditor.tsx", "src/safe.ts"]
        );
        assert_eq!(
            ranked("lamp", &["src/lampshade.ts", "src/lamp.ts"]),
            ["src/lamp.ts", "src/lampshade.ts"]
        );
    }

    #[test]
    fn letters_match_across_folders_and_are_marked_in_utf16() {
        let marked = |typed: &str, path: &str| Query::new(typed).ranges(path);
        assert_eq!(
            marked("comp/btn", "src/components/ui/button.tsx"),
            [[4, 8], [17, 19], [21, 22], [23, 24]]
        );
        assert_eq!(
            marked("fedtr", "FileEditor.tsx"),
            [[0, 1], [4, 6], [7, 8], [9, 10]]
        );
        assert_eq!(marked("oak", "\u{1f333}/Oak.md"), [[3, 6]]);
        assert!(marked("", "a.ts").is_empty());
    }
}
