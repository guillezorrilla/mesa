//! The trust Codex records for its hooks in `config.toml`, as core's agents/codex/hooks.ts reads it
//! (smol-toml's `parse`, then `trustSchema`): each `hooks.state."<source>:<event>:<g>:<h>"` table's
//! `trusted_hash`. Only a strict subset of TOML is read here: standard tables, key/value lines,
//! one-line strings, plain integers, floats and booleans, arrays and one-line inline tables. Any other
//! construct, a key or table defined twice, or a shape `trustSchema` might refuse is `None`: the
//! original then reads the file, or says why it cannot.

use std::collections::HashMap;
use std::path::Path;

use serde_json::{Map, Value, json};

/// Each state key, true when its `trusted_hash` is a non-empty string.
pub fn state(path: &Path) -> Option<Map<String, Value>> {
    let text = String::from_utf8(std::fs::read(path).ok()?).ok()?;
    let mut parser = Parser {
        s: text.chars().collect(),
        at: 0,
        defined: HashMap::new(),
        section: 0,
        trust: Map::new(),
    };
    parser.document()?;
    Some(parser.trust)
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// A `[table]` header's own table.
    Explicit,
    /// A table a header named on its way.
    Implicit,
    /// A table a dotted key made, in the section numbered.
    Dotted(usize),
    Value,
}

enum Val {
    Str(String),
    Other,
}

struct Parser {
    s: Vec<char>,
    at: usize,
    defined: HashMap<Vec<String>, Kind>,
    section: usize,
    trust: Map<String, Value>,
}

/// A character TOML allows in a comment or string: no control but tab.
fn allowed(c: char) -> bool {
    c == '\t' || !(c < ' ' || c == '\u{7f}')
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.s.get(self.at).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        let found = self.peek() == Some(c);
        self.at += usize::from(found);
        found
    }

    fn spaces(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t')) {
            self.at += 1;
        }
    }

    /// A comment to its line's end, when one starts here.
    fn comment(&mut self) -> Option<()> {
        if self.eat('#') {
            while let Some(c) = self.peek().filter(|c| *c != '\n' && *c != '\r') {
                allowed(c).then_some(())?;
                self.at += 1;
            }
        }
        Some(())
    }

    /// The end of a line: a newline (or CRLF), or the end of the file.
    fn line_end(&mut self) -> Option<()> {
        self.spaces();
        self.comment()?;
        match self.peek() {
            None => Some(()),
            Some('\n') => {
                self.at += 1;
                Some(())
            }
            Some('\r') => {
                self.at += 1;
                self.eat('\n').then_some(())
            }
            _ => None,
        }
    }

    /// Spaces, comments and newlines, as arrays allow between their values.
    fn blank(&mut self) -> Option<()> {
        loop {
            self.spaces();
            self.comment()?;
            match self.peek() {
                Some('\n') => self.at += 1,
                Some('\r') => {
                    self.at += 1;
                    self.eat('\n').then_some(())?;
                }
                _ => return Some(()),
            }
        }
    }

    fn document(&mut self) -> Option<()> {
        let mut table: Vec<String> = Vec::new();
        loop {
            self.spaces();
            match self.peek() {
                None => return Some(()),
                Some('#' | '\n' | '\r') => self.line_end()?,
                Some('[') => {
                    self.at += 1;
                    if self.peek() == Some('[') {
                        return None;
                    }
                    self.spaces();
                    table = self.key()?;
                    self.spaces();
                    self.eat(']').then_some(())?;
                    self.header(&table)?;
                    self.line_end()?;
                }
                Some(_) => {
                    let key = self.key()?;
                    self.spaces();
                    self.eat('=').then_some(())?;
                    self.spaces();
                    let value = self.value()?;
                    self.assign(&table, &key, value)?;
                    self.line_end()?;
                }
            }
        }
    }

    /// A `[header]`: its own table, and the tables on its way.
    fn header(&mut self, path: &[String]) -> Option<()> {
        for i in 1..path.len() {
            match self.defined.get(&path[..i]) {
                None => {
                    self.defined.insert(path[..i].to_vec(), Kind::Implicit);
                }
                Some(Kind::Implicit | Kind::Explicit) => {}
                Some(_) => return None,
            }
        }
        match self.defined.get(path) {
            None | Some(Kind::Implicit) => {}
            Some(_) => return None,
        }
        self.defined.insert(path.to_vec(), Kind::Explicit);
        self.section += 1;
        (1..=path.len()).all(|i| !is_hash(&path[..i])).then_some(())
    }

    fn assign(&mut self, table: &[String], key: &[String], value: Val) -> Option<()> {
        let full: Vec<String> = table.iter().chain(key).cloned().collect();
        for i in table.len() + 1..full.len() {
            match self.defined.get(&full[..i]) {
                None => {
                    self.defined
                        .insert(full[..i].to_vec(), Kind::Dotted(self.section));
                }
                Some(Kind::Dotted(s)) if *s == self.section => {}
                Some(_) => return None,
            }
            (!is_hash(&full[..i])).then_some(())?;
        }
        if self.defined.contains_key(&full) {
            return None;
        }
        self.defined.insert(full.clone(), Kind::Value);
        if is_hash(&full) {
            let Val::Str(text) = value else {
                return None;
            };
            self.trust.insert(full[2].clone(), json!(!text.is_empty()));
            return Some(());
        }
        // `hooks`, `hooks.state` and one state are objects for trustSchema.
        let table =
            full[0] == "hooks" && full.get(1).is_none_or(|k| k == "state") && full.len() <= 3;
        (!table).then_some(())
    }

    /// A dotted key: bare, basic or literal parts.
    fn key(&mut self) -> Option<Vec<String>> {
        let mut parts = vec![self.simple_key()?];
        loop {
            self.spaces();
            if !self.eat('.') {
                return Some(parts);
            }
            self.spaces();
            parts.push(self.simple_key()?);
        }
    }

    fn simple_key(&mut self) -> Option<String> {
        match self.peek()? {
            '"' => self.basic(),
            '\'' => self.literal(),
            _ => {
                let start = self.at;
                while self
                    .peek()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                {
                    self.at += 1;
                }
                (self.at > start).then(|| self.s[start..self.at].iter().collect())
            }
        }
    }

    /// A one-line basic string; a multi-line one is the original's.
    fn basic(&mut self) -> Option<String> {
        self.eat('"').then_some(())?;
        if self.peek() == Some('"') && self.s.get(self.at + 1) == Some(&'"') {
            return None;
        }
        let mut out = String::new();
        loop {
            let c = self.peek()?;
            self.at += 1;
            match c {
                '"' => return Some(out),
                '\\' => {
                    let e = self.peek()?;
                    self.at += 1;
                    out.push(match e {
                        'b' => '\u{8}',
                        't' => '\t',
                        'n' => '\n',
                        'f' => '\u{c}',
                        'r' => '\r',
                        '"' => '"',
                        '\\' => '\\',
                        'u' | 'U' => {
                            let n = if e == 'u' { 4 } else { 8 };
                            let hex: String = self.s.get(self.at..self.at + n)?.iter().collect();
                            hex.chars().all(|c| c.is_ascii_hexdigit()).then_some(())?;
                            self.at += n;
                            char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?
                        }
                        _ => return None,
                    });
                }
                c if allowed(c) => out.push(c),
                _ => return None,
            }
        }
    }

    /// A one-line literal string.
    fn literal(&mut self) -> Option<String> {
        self.eat('\'').then_some(())?;
        if self.peek() == Some('\'') && self.s.get(self.at + 1) == Some(&'\'') {
            return None;
        }
        let mut out = String::new();
        loop {
            let c = self.peek()?;
            self.at += 1;
            match c {
                '\'' => return Some(out),
                c if allowed(c) => out.push(c),
                _ => return None,
            }
        }
    }

    fn value(&mut self) -> Option<Val> {
        match self.peek()? {
            '"' => self.basic().map(Val::Str),
            '\'' => self.literal().map(Val::Str),
            '[' => {
                self.at += 1;
                loop {
                    self.blank()?;
                    if self.eat(']') {
                        return Some(Val::Other);
                    }
                    self.value()?;
                    self.blank()?;
                    if self.eat(']') {
                        return Some(Val::Other);
                    }
                    self.eat(',').then_some(())?;
                }
            }
            '{' => {
                self.at += 1;
                self.spaces();
                if self.eat('}') {
                    return Some(Val::Other);
                }
                let mut keys: Vec<String> = Vec::new();
                loop {
                    self.spaces();
                    let key = self.key()?;
                    // A dotted key inside an inline table is the original's.
                    let [key] = <[String; 1]>::try_from(key).ok()?;
                    (!keys.contains(&key)).then_some(())?;
                    keys.push(key);
                    self.spaces();
                    self.eat('=').then_some(())?;
                    self.spaces();
                    self.value()?;
                    self.spaces();
                    if self.eat('}') {
                        return Some(Val::Other);
                    }
                    self.eat(',').then_some(())?;
                    self.spaces();
                    if self.peek() == Some('}') {
                        return None;
                    }
                }
            }
            _ => {
                let start = self.at;
                while self.peek().is_some_and(|c| {
                    c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.' | '_')
                }) {
                    self.at += 1;
                }
                let token: String = self.s[start..self.at].iter().collect();
                scalar(&token).then_some(Val::Other)
            }
        }
    }
}

/// One state's `trusted_hash`, which trustSchema reads as an optional string.
fn is_hash(path: &[String]) -> bool {
    path.len() == 4 && path[0] == "hooks" && path[1] == "state" && path[3] == "trusted_hash"
}

/// `true`, `false`, a plain decimal integer of at most 18 digits, or a plain float.
fn scalar(token: &str) -> bool {
    if token == "true" || token == "false" {
        return true;
    }
    let body = token.strip_prefix(['+', '-']).unwrap_or(token);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let (int, frac) = match mantissa.split_once('.') {
        Some((int, frac)) => (int, Some(frac)),
        None => (mantissa, None),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let int_ok = digits(int) && (int == "0" || !int.starts_with('0')) && int.len() <= 18;
    let frac_ok = frac.is_none_or(digits);
    let exp_ok = exponent.is_none_or(|e| digits(e.strip_prefix(['+', '-']).unwrap_or(e)));
    int_ok && frac_ok && exp_ok
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<Map<String, Value>> {
        let dir = std::env::temp_dir().join(format!("mesa-trust-{}", crate::state::uuid()?));
        std::fs::create_dir_all(&dir).ok()?;
        let file = dir.join("config.toml");
        std::fs::write(&file, text).ok()?;
        let read = state(&file);
        let _ = std::fs::remove_dir_all(&dir);
        read
    }

    #[test]
    fn reads_trust_and_refuses_what_it_cannot_judge() {
        let text = "model = \"o3\" # pick\nnotify = [\n  \"a\",\n  'b', # c\n]\n\n[mcp_servers.x]\nenv = { A = \"1\", B = 2 }\n\n[hooks.state.\"/h.json:stop:0:0\"]\ntrusted_hash = \"sha256:1\"\n[hooks.state.'/h.json:session_start:0:0']\ntrusted_hash = \"\"\n";
        let state = read(text).unwrap();
        assert_eq!(state.get("/h.json:stop:0:0"), Some(&json!(true)));
        assert_eq!(state.get("/h.json:session_start:0:0"), Some(&json!(false)));
        for bad in [
            "a = 1\na = 2\n",
            "[a]\n[a]\n",
            "hooks = 1\n",
            "[hooks.state.\"k\"]\ntrusted_hash = 1\n",
            "a = \"\"\"x\"\"\"\n",
            "[[a]]\n",
            "a = 1979-05-27\n",
            "a = { b = 1, }\n",
            "a = 01\n",
            "a = 1 b\n",
        ] {
            assert!(read(bad).is_none(), "{bad}");
        }
    }
}
