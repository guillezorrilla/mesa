//! Words, texts and marks of a source file, without its comments.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Language {
    Script,
    Python,
    /// Ruby and Elixir: blocks follow the indentation, as in Python.
    Ruby,
    Php,
    Go,
    Rust,
    Other,
}

impl Language {
    pub fn of(file: &str) -> Self {
        match file.rsplit('.').next().unwrap_or_default() {
            "js" | "jsx" | "ts" | "tsx" | "mts" | "mjs" => Self::Script,
            "py" => Self::Python,
            "rb" | "exs" => Self::Ruby,
            "php" => Self::Php,
            "go" => Self::Go,
            "rs" => Self::Rust,
            _ => Self::Other,
        }
    }

    pub fn indented(self) -> bool {
        matches!(self, Self::Python | Self::Ruby)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Word,
    /// A string literal, held without its quotes.
    Text,
    Mark,
}

pub(super) struct Token<'a> {
    pub kind: Kind,
    pub text: &'a str,
    pub line: usize,
    pub column: usize,
    /// The first on its line.
    pub first: bool,
}

impl Token<'_> {
    pub fn is(&self, mark: &str) -> bool {
        self.kind == Kind::Mark && self.text == mark
    }

    pub fn word(&self, word: &str) -> bool {
        self.kind == Kind::Word && self.text == word
    }
}

const MARKS: [&str; 16] = [
    "===", "!==", "==", "!=", "=>", "->", "?.", "!.", "::", ":=", "<=", ">=", "&&", "||", "+=",
    "-=",
];

pub(super) fn lex(text: &str, language: Language) -> Vec<Token<'_>> {
    let mut out: Vec<Token> = Vec::new();
    let (mut at, mut line, mut start, mut first) = (0, 1, 0, true);
    while let Some(ch) = text[at..].chars().next() {
        let rest = &text[at..];
        let length = if ch.is_whitespace() {
            ch.len_utf8()
        } else if let Some(length) = comment(rest, language, first) {
            length
        } else {
            let (kind, open, inner, length) = token(rest, language, out.last());
            let text = &rest[open..open + inner];
            out.push(Token {
                kind,
                // A member is a member, however the language spells it.
                text: match text {
                    "?." | "!." if kind == Kind::Mark => ".",
                    "->" if kind == Kind::Mark && language == Language::Php => ".",
                    _ => text,
                },
                line,
                column: at - start,
                first,
            });
            first = false;
            length
        };
        let passed = &rest[..length];
        if let Some(end) = passed.rfind('\n') {
            line += passed.matches('\n').count();
            start = at + end + 1;
            first = true;
        }
        at += length;
    }
    out
}

fn comment(rest: &str, language: Language, first: bool) -> Option<usize> {
    let until = |end: &str| rest.find(end).map_or(rest.len(), |at| at + end.len());
    let hash = matches!(language, Language::Python | Language::Ruby | Language::Php);
    if (hash && rest.starts_with('#') && !rest.starts_with("#["))
        || (!language.indented() && rest.starts_with("//"))
    {
        return Some(rest.find('\n').unwrap_or(rest.len()));
    }
    if !language.indented() && rest.starts_with("/*") {
        return Some(until("*/"));
    }
    (language == Language::Ruby && first && rest.starts_with("=begin")).then(|| until("\n=end"))
}

/// Its kind, where its text starts and how long that is, and the length of the whole token.
fn token(rest: &str, language: Language, last: Option<&Token>) -> (Kind, usize, usize, usize) {
    if let Some((open, inner, close)) = quoted(rest, language) {
        return (Kind::Text, open, inner, open + inner + close);
    }
    let word = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
        .unwrap_or(rest.len());
    if word > 0 {
        return (Kind::Word, 0, word, word);
    }
    let length = pattern(rest, language, last)
        .or_else(|| Some(MARKS.iter().find(|mark| rest.starts_with(**mark))?.len()))
        .unwrap_or_else(|| rest.chars().next().map_or(1, char::len_utf8));
    (Kind::Mark, 0, length, length)
}

/// The lengths of a string literal's opening, content and closing.
fn quoted(rest: &str, language: Language) -> Option<(usize, usize, usize)> {
    use Language::{Go, Other, Php, Python, Ruby, Rust, Script};
    if language == Rust {
        let raw = rest.strip_prefix('b').unwrap_or(rest);
        if let Some(raw) = raw.strip_prefix('r') {
            let hashes = raw.len() - raw.trim_start_matches('#').len();
            if raw[hashes..].starts_with('"') {
                let open = rest.len() - raw.len() + hashes + 1;
                let close = format!("\"{}", "#".repeat(hashes));
                return Some(match rest[open..].find(&close) {
                    Some(inner) => (open, inner, close.len()),
                    None => (open, rest.len() - open, 0),
                });
            }
        }
    }
    let quote = rest
        .chars()
        .next()
        .filter(|c| matches!(c, '"' | '\'' | '`'))?;
    let triple = rest.get(..3).unwrap_or_default();
    if (triple == "\"\"\"" && !matches!(language, Script | Go))
        || (triple == "'''" && language == Python)
    {
        return Some(match rest[3..].find(triple) {
            Some(inner) => (3, inner, 3),
            None => (3, rest.len() - 3, 0),
        });
    }
    if quote == '`' && !matches!(language, Script | Go) {
        return None;
    }
    if quote == '\'' && matches!(language, Go | Rust | Other) {
        // A character, else the lifetime or label a lone quote starts.
        let mut chars = rest[1..].char_indices();
        let (_, first) = chars.next()?;
        let end = if first == '\\' {
            rest[1..]
                .char_indices()
                .skip(2)
                .find(|(_, c)| *c == '\'')?
                .0
        } else {
            chars.next().filter(|(_, c)| *c == '\'')?.0
        };
        return Some((1, end, 1));
    }
    let lines = quote == '`' || matches!(language, Ruby | Php | Rust);
    let mut escaped = false;
    for (at, ch) in rest[1..].char_indices() {
        if escaped {
            escaped = false;
        } else if ch == '\\' && !(quote == '`' && language == Go) {
            escaped = true;
        } else if ch == quote {
            return Some((1, at, 1));
        } else if ch == '\n' && !lines {
            return Some((1, at, 0));
        }
    }
    Some((1, rest.len() - 1, 0))
}

/// A script's regular expression, whose quotes open no string.
fn pattern(rest: &str, language: Language, last: Option<&Token>) -> Option<usize> {
    let starts = last.is_none_or(|last| {
        last.word("return")
            || (last.kind == Kind::Mark && !matches!(last.text, ")" | "]" | "}" | "<" | "."))
    });
    if language != Language::Script || !rest.starts_with('/') || !starts {
        return None;
    }
    let (mut escaped, mut set) = (false, false);
    for (at, ch) in rest.char_indices().skip(1) {
        match ch {
            '\n' => return None,
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '[' => set = true,
            ']' => set = false,
            '/' if !set => return Some(at + 1),
            _ => {}
        }
    }
    None
}
