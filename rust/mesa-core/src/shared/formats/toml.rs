//! A TOML document as smol-toml (`parse`) reads it, for the parts Mesa looks at (Codex's
//! config.toml). A conservative subset: strings, decimal numbers, booleans, arrays,
//! one-line inline tables, `[table]` and `[[array]]` headers, dotted keys within their own section.
//! Anything else (dates, other number forms, a table defined twice or extended
//! in a way only TOML's finer rules allow) is `None`: the original reads it and says whether it is
//! valid. What this accepts, smol-toml accepts the same way.

use serde_json::{Map, Value};

/// How a table came to be: TOML's rules on extending it differ.
#[derive(Clone, Copy, PartialEq)]
enum How {
    Implicit,
    Header,
    /// By a dotted key in the section with this number.
    Dotted(usize),
}

enum Item {
    Value(Value),
    Table(Table),
    Tables(Vec<Table>),
}

struct Table {
    how: How,
    entries: Vec<(String, Item)>,
}

impl Table {
    fn new(how: How) -> Table {
        Table {
            how,
            entries: Vec::new(),
        }
    }

    fn get(&mut self, key: &str) -> Option<&mut Item> {
        self.entries
            .iter_mut()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }

    fn to_value(&self) -> Value {
        let mut map = Map::new();
        for (k, item) in &self.entries {
            let value = match item {
                Item::Value(v) => v.clone(),
                Item::Table(t) => t.to_value(),
                Item::Tables(ts) => Value::Array(ts.iter().map(Table::to_value).collect()),
            };
            map.insert(k.clone(), value);
        }
        Value::Object(map)
    }
}

/// The document as JSON-like values (numbers as their f64), or `None` outside the subset.
pub fn parse(text: &str) -> Option<Value> {
    // Control characters other than tab and a CRLF's CR: the original judges them.
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let lone_cr = c == '\r' && chars.peek() != Some(&'\n');
        if lone_cr || (c < ' ' && !matches!(c, '\t' | '\n' | '\r')) || c == '\u{7f}' {
            return None;
        }
    }
    let text = text.replace("\r\n", "\n");
    let mut p = Parser {
        s: text.as_bytes(),
        at: 0,
        text: &text,
    };
    let mut root = Table::new(How::Header);
    // The path of the table key/values go to, and the section's number.
    let mut current: Vec<String> = Vec::new();
    let mut section = 0;
    loop {
        p.spaces();
        match p.peek() {
            None => break,
            Some(b'\n') => {
                p.at += 1;
                continue;
            }
            Some(b'#') => p.comment(),
            Some(b'[') => {
                p.at += 1;
                let many = p.eat(b'[');
                p.spaces();
                let path = p.key()?;
                p.spaces();
                if !p.eat(b']') || (many && !p.eat(b']')) {
                    return None;
                }
                section += 1;
                header(&mut root, &path, many)?;
                current = path;
            }
            Some(_) => {
                let path = p.key()?;
                p.spaces();
                if !p.eat(b'=') {
                    return None;
                }
                p.spaces();
                let value = p.value()?;
                let table = locate(&mut root, &current)?;
                assign(table, &path, value, section)?;
            }
        }
        p.spaces();
        if p.peek() == Some(b'#') {
            p.comment();
        }
        match p.peek() {
            None => break,
            Some(b'\n') => p.at += 1,
            Some(_) => return None,
        }
    }
    Some(root.to_value())
}

/// The table at `path` from the root, through the last of each array of tables.
fn locate<'a>(root: &'a mut Table, path: &[String]) -> Option<&'a mut Table> {
    let mut table = root;
    for key in path {
        table = match table.get(key)? {
            Item::Table(t) => t,
            Item::Tables(ts) => ts.last_mut()?,
            Item::Value(_) => return None,
        };
    }
    Some(table)
}

/// A `[path]` or `[[path]]` header: its parents made implicit as needed, then the table.
fn header(root: &mut Table, path: &[String], many: bool) -> Option<()> {
    let (last, parents) = path.split_last()?;
    let mut table = root;
    for key in parents {
        if table.get(key).is_none() {
            let implicit = Item::Table(Table::new(How::Implicit));
            table.entries.push((key.clone(), implicit));
        }
        table = match table.get(key)? {
            Item::Table(t) if matches!(t.how, How::Implicit | How::Header) => t,
            Item::Tables(ts) => ts.last_mut()?,
            _ => return None,
        };
    }
    match (table.get(last), many) {
        (None, false) => {
            let made = Item::Table(Table::new(How::Header));
            table.entries.push((last.clone(), made));
        }
        (None, true) => {
            let made = Item::Tables(vec![Table::new(How::Header)]);
            table.entries.push((last.clone(), made));
        }
        (Some(Item::Table(t)), false) if t.how == How::Implicit => t.how = How::Header,
        (Some(Item::Tables(ts)), true) => ts.push(Table::new(How::Header)),
        _ => return None,
    }
    Some(())
}

/// `a.b.c = value` in `table`: tables made by dotted keys only within this section.
fn assign(table: &mut Table, path: &[String], value: Value, section: usize) -> Option<()> {
    let (last, parents) = path.split_last()?;
    let mut table = table;
    for key in parents {
        if table.get(key).is_none() {
            let dotted = Item::Table(Table::new(How::Dotted(section)));
            table.entries.push((key.clone(), dotted));
        }
        table = match table.get(key)? {
            Item::Table(t) if t.how == How::Dotted(section) => t,
            _ => return None,
        };
    }
    if table.get(last).is_some() {
        return None;
    }
    table.entries.push((last.clone(), Item::Value(value)));
    Some(())
}

/// What the escape after a backslash stands for (TOML 1.0's).
fn escaped(chars: &mut std::str::CharIndices) -> Option<char> {
    let (_, kind) = chars.next()?;
    let digits = match kind {
        'b' => return Some('\u{8}'),
        't' => return Some('\t'),
        'n' => return Some('\n'),
        'f' => return Some('\u{c}'),
        'r' => return Some('\r'),
        '"' | '\\' => return Some(kind),
        'u' => 4,
        'U' => 8,
        _ => return None,
    };
    let hex: String = (0..digits)
        .map(|_| chars.next().map(|(_, c)| c))
        .collect::<Option<_>>()?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    char::from_u32(u32::from_str_radix(&hex, 16).ok()?)
}

struct Parser<'a> {
    s: &'a [u8],
    at: usize,
    text: &'a str,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.at).copied()
    }

    fn eat(&mut self, b: u8) -> bool {
        let found = self.peek() == Some(b);
        if found {
            self.at += 1;
        }
        found
    }

    fn spaces(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.at += 1;
        }
    }

    fn comment(&mut self) {
        while !matches!(self.peek(), None | Some(b'\n')) {
            self.at += 1;
        }
    }

    /// Spaces, newlines and comments, as an array allows between its values.
    fn gaps(&mut self) {
        loop {
            self.spaces();
            match self.peek() {
                Some(b'\n') => self.at += 1,
                Some(b'#') => self.comment(),
                _ => return,
            }
        }
    }

    /// A key, dotted or not: bare, or a non-empty quoted one.
    fn key(&mut self) -> Option<Vec<String>> {
        let mut parts = Vec::new();
        loop {
            let part = match self.peek()? {
                b'"' => self.basic()?,
                b'\'' => self.literal()?,
                _ => {
                    let start = self.at;
                    while self
                        .peek()
                        .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                    {
                        self.at += 1;
                    }
                    self.text.get(start..self.at)?.to_owned()
                }
            };
            if part.is_empty() {
                return None;
            }
            parts.push(part);
            self.spaces();
            if !self.eat(b'.') {
                return Some(parts);
            }
            self.spaces();
        }
    }

    fn value(&mut self) -> Option<Value> {
        let rest = &self.s[self.at..];
        match self.peek()? {
            b'"' if rest.starts_with(b"\"\"\"") => self.lines('"').map(Value::String),
            b'"' => self.basic().map(Value::String),
            b'\'' if rest.starts_with(b"'''") => self.lines('\'').map(Value::String),
            b'\'' => self.literal().map(Value::String),
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                loop {
                    self.gaps();
                    if self.eat(b']') {
                        return Some(Value::Array(items));
                    }
                    items.push(self.value()?);
                    self.gaps();
                    if self.eat(b']') {
                        return Some(Value::Array(items));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'{' => {
                self.at += 1;
                // TOML 1.0's inline table: one line, no trailing comma.
                let mut table = Table::new(How::Dotted(usize::MAX));
                self.spaces();
                if self.eat(b'}') {
                    return Some(Value::Object(Map::new()));
                }
                loop {
                    self.spaces();
                    let path = self.key()?;
                    self.spaces();
                    if !self.eat(b'=') {
                        return None;
                    }
                    self.spaces();
                    let value = self.value()?;
                    assign(&mut table, &path, value, usize::MAX)?;
                    self.spaces();
                    if self.eat(b'}') {
                        return Some(table.to_value());
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b't' if rest.starts_with(b"true") => {
                self.at += 4;
                self.ended().then_some(Value::Bool(true))
            }
            b'f' if rest.starts_with(b"false") => {
                self.at += 5;
                self.ended().then_some(Value::Bool(false))
            }
            _ => self.number(),
        }
    }

    /// A value ends at a space, a newline, a comment, a comma or a closing bracket.
    fn ended(&self) -> bool {
        matches!(
            self.peek(),
            None | Some(b' ' | b'\t' | b'\n' | b'#' | b',' | b']' | b'}')
        )
    }

    /// A decimal integer or float: sign, digits with single underscores between them, no leading
    /// zero, then an optional fraction and exponent.
    fn number(&mut self) -> Option<Value> {
        let start = self.at;
        if matches!(self.peek(), Some(b'+' | b'-')) {
            self.at += 1;
        }
        let int = self.digits()?;
        if int.len() > 1 && int.starts_with('0') {
            return None;
        }
        if self.eat(b'.') {
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            self.digits()?;
        }
        if !self.ended() {
            return None;
        }
        let text = self.text.get(start..self.at)?.replace('_', "");
        let n: f64 = text.parse().ok()?;
        // An integer past 2^53 is one JS numbers do not hold: smol-toml's call.
        let integer = !text.contains(['.', 'e', 'E']);
        if integer && n.abs() > 9_007_199_254_740_991.0 {
            return None;
        }
        serde_json::Number::from_f64(n).map(Value::Number)
    }

    /// Digits with single underscores between them.
    fn digits(&mut self) -> Option<String> {
        let start = self.at;
        loop {
            if !self.peek()?.is_ascii_digit() {
                return None;
            }
            while self.peek().is_some_and(|b| b.is_ascii_digit()) {
                self.at += 1;
            }
            let next_digit = self.s.get(self.at + 1).is_some_and(u8::is_ascii_digit);
            if !(self.peek() == Some(b'_') && next_digit) {
                break;
            }
            self.at += 1;
        }
        Some(self.text.get(start..self.at)?.replace('_', ""))
    }

    /// A one-line basic string and its escapes (TOML 1.0's).
    fn basic(&mut self) -> Option<String> {
        self.at += 1;
        let mut out = String::new();
        let rest = self.text.get(self.at..)?;
        let mut chars = rest.char_indices();
        while let Some((i, c)) = chars.next() {
            match c {
                '"' => {
                    self.at += i + 1;
                    return Some(out);
                }
                '\n' => return None,
                '\\' => {
                    out.push(escaped(&mut chars)?);
                }
                c => out.push(c),
            }
        }
        None
    }

    /// A string over several lines between three of `quote`: basic with `"`, literal with `'`. Up to two
    /// more of them at its end are its own.
    fn lines(&mut self, quote: char) -> Option<String> {
        self.at += 3;
        self.eat(b'\n');
        let mut out = String::new();
        loop {
            let rest = self.text.get(self.at..)?;
            let c = rest.chars().next()?;
            if c == quote {
                let run = rest.chars().take_while(|c| *c == quote).count();
                let own = if run < 3 { run } else { run - 3 };
                if own > 2 {
                    return None;
                }
                out.extend(std::iter::repeat_n(quote, own));
                self.at += run;
                if run >= 3 {
                    return Some(out);
                }
            } else if c == '\\' && quote == '"' {
                let after = &rest[1..];
                // At the end of a line it takes the break and the spaces after it away.
                if after.trim_start_matches([' ', '\t']).starts_with('\n') {
                    let next = after.trim_start_matches([' ', '\t', '\n']);
                    self.at += rest.len() - next.len();
                } else {
                    let mut chars = after.char_indices();
                    out.push(escaped(&mut chars)?);
                    self.at += rest.len() - chars.as_str().len();
                }
            } else {
                out.push(c);
                self.at += c.len_utf8();
            }
        }
    }

    /// A one-line literal string.
    fn literal(&mut self) -> Option<String> {
        self.at += 1;
        let rest = self.text.get(self.at..)?;
        let end = rest.find(['\'', '\n'])?;
        if rest.as_bytes()[end] != b'\'' {
            return None;
        }
        self.at += end + 1;
        Some(rest[..end].to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_a_codex_config() {
        let text = concat!(
            "model = \"gpt\" # c\n[mcp_servers.x]\ncommand = 'npx'\n",
            "args = [\n  \"-y\", # one\n  \"pkg\",\n]\nenv = { A = \"1\", b.c = 2 }\n",
            "[projects.\"/a b\"]\ntrust_level = \"trusted\"\n\n",
            "[[skills.config]]\npath = \"/s/one\"\nenabled = false\n",
            "[[skills.config]]\npath = \"/s/\\U00000074wo\"\nenabled = true\n",
            "[features]\nn = -1_000\nf = 1.5e3\n"
        );
        assert_eq!(
            parse(text),
            Some(json!({
                "model": "gpt",
                "mcp_servers": {"x": {"command": "npx", "args": ["-y", "pkg"], "env": {"A": "1", "b": {"c": 2.0}}}},
                "projects": {"/a b": {"trust_level": "trusted"}},
                "skills": {"config": [{"path": "/s/one", "enabled": false}, {"path": "/s/two", "enabled": true}]},
                "features": {"n": -1000.0, "f": 1500.0},
            }))
        );
    }

    #[test]
    fn reads_a_string_over_several_lines() {
        for (text, is) in [
            ("a = \"\"\"x\"\"\"", "x"),
            (
                "a = \"\"\"\none\n[b] # \"two\"\n\"\"\"",
                "one\n[b] # \"two\"\n",
            ),
            ("a = \"\"\"x \\\n   y\\t\\\"\"\"\"\"\" # c", "x y\t\"\"\""),
            ("a = '''\nC:\\x ''y'''''", "C:\\x ''y''"),
            ("a = \"\"\"\"\"\"", ""),
        ] {
            assert_eq!(parse(text), Some(json!({"a": is})), "{text}");
            let more = format!("{text}\nb = 1");
            assert_eq!(parse(&more).unwrap()["b"], 1.0, "{text}");
        }
    }

    #[test]
    fn leaves_the_rest_to_the_original() {
        for text in [
            "a = 1\na = 2",
            "[a]\n[a]",
            "a.b = 1\n[a]",
            "[x.y]\n[x]\ny.z = 1",
            "a = \"\"\"x\"\"",
            "a = \"\"\"\\q\"\"\"",
            "a = '''x''''''",
            "a = 1979-05-27",
            "a = 0x1f",
            "a = 01",
            "a = 1__0",
            "a = inf",
            "a = { b = 1, }",
            "a = \"\\e\"",
            "a = \"x",
            "a = 1 b",
            "\"\" = 1",
            "a = \"\u{1}\"",
            "a = [1 2]",
            "[[a]]\n[a]",
            "a = 1\r",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }
}
