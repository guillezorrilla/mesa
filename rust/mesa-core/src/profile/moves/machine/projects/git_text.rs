//! The text of a repository's settings, read piece by piece as git reads it (its config.c).

use std::iter::Peekable;
use std::str::CharIndices;

pub(super) enum Piece<'a> {
    Section {
        /// In small letters.
        name: String,
        /// The name in quotes after it.
        sub: Option<String>,
        raw: &'a str,
    },
    Set(Set<'a>),
}

pub(super) struct Set<'a> {
    /// In small letters.
    pub key: String,
    /// Without its quotes, escapes and comment; none when it has no `=`.
    pub value: Option<String>,
    pub commented: bool,
    raw: &'a str,
}

impl Set<'_> {
    /// The setting as it was written.
    pub fn line(&self) -> String {
        format!(
            "\t{}\n",
            self.raw.trim_start().trim_end_matches(['\n', '\r'])
        )
    }
}

struct Reader<'a> {
    text: &'a str,
    chars: Peekable<CharIndices<'a>>,
}

impl Reader<'_> {
    fn at(&mut self) -> usize {
        self.chars.peek().map_or(self.text.len(), |(at, _)| *at)
    }

    fn peek(&mut self) -> Option<char> {
        self.chars.peek().map(|(_, c)| *c)
    }

    /// The next character, the two that end a line on Windows as one.
    fn next(&mut self) -> Option<char> {
        let (at, c) = self.chars.next()?;
        if c == '\r' && self.text[at..].starts_with("\r\n") {
            self.chars.next();
            return Some('\n');
        }
        Some(c)
    }

    /// Passes over what `skips`.
    fn skip(&mut self, skips: impl Fn(char) -> bool) {
        while self.peek().is_some_and(&skips) {
            self.next();
        }
    }

    /// The name of a section, whose `[` was read, and the one in quotes after it.
    fn section(&mut self) -> Option<(String, Option<String>)> {
        let mut name = String::new();
        loop {
            match self.next()? {
                ']' => return Some((name, None)),
                ' ' | '\t' => break,
                c if c.is_ascii_alphanumeric() || c == '-' || c == '.' => {
                    name.push(c.to_ascii_lowercase());
                }
                _ => return None,
            }
        }
        self.skip(|c| c == ' ' || c == '\t');
        if self.next()? != '"' {
            return None;
        }
        let mut sub = String::new();
        loop {
            match self.next()? {
                '\n' => return None,
                '"' => break,
                '\\' => sub.push(self.next().filter(|c| *c != '\n')?),
                c => sub.push(c),
            }
        }
        (self.next()? == ']').then_some((name, Some(sub)))
    }

    /// The value after a `=`, up to the end of its line, and whether a comment followed it.
    fn value(&mut self) -> Option<(String, bool)> {
        let (mut value, mut end) = (String::new(), 0);
        let (mut quoted, mut commented) = (false, false);
        loop {
            match self.next() {
                None | Some('\n') if quoted => return None,
                None | Some('\n') => break,
                _ if commented => {}
                Some(c) if c.is_ascii_whitespace() && !quoted => {
                    if !value.is_empty() {
                        value.push(c);
                    }
                    continue;
                }
                Some('#' | ';') if !quoted => commented = true,
                Some('"') => quoted = !quoted,
                Some('\\') => match self.next()? {
                    '\n' => continue,
                    't' => value.push('\t'),
                    'n' => value.push('\n'),
                    'b' => value.push('\u{8}'),
                    c @ ('\\' | '"') => value.push(c),
                    _ => return None,
                },
                Some(c) => value.push(c),
            }
            if !commented {
                end = value.len();
            }
        }
        value.truncate(end);
        Some((value, commented))
    }

    /// The setting whose name is next.
    fn set(&mut self) -> Option<(String, Option<(String, bool)>)> {
        if !self.peek()?.is_ascii_alphabetic() {
            return None;
        }
        let mut key = String::new();
        while let Some(c) = self
            .peek()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        {
            key.push(c.to_ascii_lowercase());
            self.next();
        }
        self.skip(|c| c == ' ' || c == '\t');
        match self.next() {
            None | Some('\n') => Some((key, None)),
            Some('=') => Some((key, Some(self.value()?))),
            _ => None,
        }
    }
}

/// The pieces of `text` without its comments, and whether git reads all of it: after a mistake none follows.
pub(super) fn read(text: &str) -> (Vec<Piece<'_>>, bool) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut reader = Reader {
        text,
        chars: text.char_indices().peekable(),
    };
    let mut pieces = Vec::new();
    loop {
        reader.skip(|c| c.is_ascii_whitespace());
        let start = reader.at();
        let piece = match reader.peek() {
            None => return (pieces, true),
            Some('#' | ';') => {
                while !matches!(reader.next(), None | Some('\n')) {}
                continue;
            }
            Some('[') => {
                reader.next();
                let section = reader.section();
                section.map(|(name, sub)| Piece::Section {
                    name,
                    sub,
                    raw: &text[start..reader.at()],
                })
            }
            Some(_) => reader.set().map(|(key, value)| {
                let commented = value.as_ref().is_some_and(|(_, commented)| *commented);
                Piece::Set(Set {
                    key,
                    value: value.map(|(value, _)| value),
                    commented,
                    raw: &text[start..reader.at()],
                })
            }),
        };
        match piece {
            Some(piece) => pieces.push(piece),
            None => return (pieces, false),
        }
    }
}

/// `value` as it is written in the settings.
pub(super) fn written(value: &str) -> String {
    let plain =
        value.trim() == value && !value.contains(['#', ';', '"', '\\', '\n', '\t', '\u{8}']);
    if plain {
        return value.to_owned();
    }
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '\n' => out += "\\n",
            '\t' => out += "\\t",
            '\u{8}' => out += "\\b",
            '"' | '\\' => out.extend(['\\', c]),
            c => out.push(c),
        }
    }
    out + "\""
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each setting as `section.key=value`.
    fn all(text: &str) -> (Vec<String>, bool) {
        let (pieces, whole) = read(text);
        let mut of = String::new();
        let mut all = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Section { name, sub, .. } => {
                    of = sub.map_or(name.clone(), |sub| format!("{name}.{sub}"));
                }
                Piece::Set(set) => {
                    let value = set.value.unwrap_or("(none)".to_owned());
                    assert_eq!(
                        read(&format!("k = {}", written(&value))).0.len(),
                        1,
                        "{value}"
                    );
                    all.push(format!("{of}.{}={value}", set.key));
                }
            }
        }
        (all, whole)
    }

    #[test]
    fn it_reads_settings_as_git_does() {
        let text = concat!(
            "# a comment \\\n; one of Windows\r\n[Http]\tExtraHeader\t= one\n[a \"b\\\"]c\"]k=v\r\n",
            "bare\n x = 1 # not \\\n y = \"a # b\" c  \n z = a\\\nb\n w = C:\\\\\n v = 2",
        );
        let want = [
            "http.extraheader=one",
            "a.b\"]c.k=v",
            "a.b\"]c.bare=(none)",
            "a.b\"]c.x=1",
            "a.b\"]c.y=a # b c",
            "a.b\"]c.z=ab",
            "a.b\"]c.w=C:\\",
            "a.b\"]c.v=2",
        ];
        assert_eq!(all(text), (want.map(str::to_owned).to_vec(), true));
        // Git refuses such a file; what comes before is read.
        for wrong in ["k = \"open\n", "[a \"b]\n", "k = \\x\n", "1k = 2\n"] {
            let (read, whole) = all(&format!("[a]\nk = 1\n{wrong}"));
            assert_eq!((read, whole), (vec!["a.k=1".to_owned()], false), "{wrong}");
        }
    }
}
