//! Read tokens of the closed grammar. A comment is blank space and a string is taken as written.
use crate::api::Unsupported::{self, Script};
use serde_json::Value;

pub(super) fn line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '$')
}

/// Blank out comments. A line comment keeps its line end, which can close a statement.
pub(super) fn uncommented(source: &str) -> Option<String> {
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    let mut quote = None;
    while let Some(c) = chars.next() {
        if quote.is_some() {
            if c == '\\' {
                out.push(c);
                out.extend(chars.next());
                continue;
            }
            if quote == Some(c) {
                quote = None;
            }
        } else if matches!(c, '\'' | '"' | '`') {
            quote = Some(c);
        } else if c == '/' && out.trim_end().ends_with("match(") {
            // A pattern can hold quotes and slashes.
            out.push(c);
            let mut class = false;
            loop {
                let next = chars.next().filter(|c| !line_end(*c))?;
                out.push(next);
                match next {
                    '\\' => out.push(chars.next().filter(|c| !line_end(*c))?),
                    '[' => class = true,
                    ']' => class = false,
                    '/' if !class => break,
                    _ => {}
                }
            }
            continue;
        } else if c == '/' && chars.peek() == Some(&'/') {
            while chars.next_if(|c| !line_end(*c)).is_some() {}
            continue;
        } else if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            let mut last = ' ';
            loop {
                let next = chars.next()?;
                if last == '*' && next == '/' {
                    break;
                }
                if line_end(next) {
                    out.push(next);
                }
                last = next;
            }
            out.push(' ');
            continue;
        }
        out.push(c);
    }
    Some(out)
}

pub(super) struct Cursor<'a>(pub &'a str);

impl<'a> Cursor<'a> {
    pub fn eat(&mut self, token: &str) -> bool {
        if let Some(rest) = self.0.trim_start().strip_prefix(token) {
            self.0 = rest;
            return true;
        }
        false
    }

    /// Take the first of `tokens` that ends where a name ends.
    pub fn word(&mut self, tokens: &[&'static str]) -> Option<&'static str> {
        let text = self.0.trim_start();
        let (token, rest) = tokens.iter().find_map(|token| {
            let rest = text.strip_prefix(token)?;
            (!rest.starts_with(word)).then_some((*token, rest))
        })?;
        self.0 = rest;
        Some(token)
    }

    /// Before JavaScript's own `.length`, which is no field.
    pub fn at_length(&self) -> bool {
        let rest = self.0.trim_start().strip_prefix(".length");
        rest.is_some_and(|rest| !rest.starts_with(word))
    }

    pub fn need(&mut self, token: &str) -> Result<(), Unsupported> {
        self.eat(token).then_some(()).ok_or(Script)
    }

    pub fn done(&self) -> bool {
        self.0.trim_start().is_empty()
    }

    /// A semicolon, a new line, the end of the script or the end of a block.
    pub fn end(&mut self) -> bool {
        if self.eat(";") {
            while self.eat(";") {}
            return true;
        }
        let text = self.0.trim_start();
        text.is_empty()
            || text.starts_with('}')
            || self.0[..self.0.len() - text.len()].contains(line_end)
    }

    pub fn name(&mut self) -> Result<&'a str, Unsupported> {
        let text = self.0.trim_start();
        let len = text.find(|c| !word(c)).unwrap_or(text.len());
        if len == 0 || len > 64 || text.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(Script);
        }
        self.0 = &text[len..];
        Ok(&text[..len])
    }

    pub fn quoted(&mut self) -> Result<&'a str, Unsupported> {
        let quote = if self.eat("'") {
            '\''
        } else if self.eat("`") {
            '`'
        } else {
            self.need("\"")?;
            '"'
        };
        let (text, rest) = self.0.split_once(quote).ok_or(Script)?;
        if text.contains('\\') || text.contains(line_end) || quote == '`' && text.contains("${") {
            return Err(Script);
        }
        self.0 = rest;
        Ok(text)
    }

    pub fn number(&mut self) -> Result<u16, Unsupported> {
        let value = self.0.trim_start();
        let len = value.bytes().take_while(u8::is_ascii_digit).count();
        if len > 1 && value.starts_with('0') {
            return Err(Script);
        }
        self.0 = &value[len..];
        value[..len].parse().map_err(|_| Script)
    }

    /// `/pattern/` or `/pattern/i`.
    pub fn pattern(&mut self) -> Result<(&'a str, bool), Unsupported> {
        self.need("/")?;
        let (mut escaped, mut class) = (false, false);
        let end = self.0.find(|c| {
            let ends = c == '/' && !escaped && !class;
            match c {
                _ if escaped => {}
                '[' => class = true,
                ']' => class = false,
                _ => {}
            }
            escaped = c == '\\' && !escaped;
            ends
        });
        let (pattern, rest) = self.0.split_at(end.ok_or(Script)?);
        self.0 = &rest[1..];
        let ignore_case = self.0.starts_with('i');
        self.0 = &self.0[usize::from(ignore_case)..];
        if self.0.starts_with(word) {
            return Err(Script);
        }
        Ok((pattern, ignore_case))
    }

    /// An object, a list or a literal, written out in full.
    pub fn value(&mut self, depth: u8) -> Result<Value, Unsupported> {
        if depth > 16 {
            return Err(Script);
        }
        if self.eat("[") {
            let mut items = vec![];
            while !self.eat("]") {
                items.push(self.value(depth + 1)?);
                if !self.eat(",") {
                    self.need("]")?;
                    break;
                }
            }
            return Ok(items.into());
        }
        if !self.eat("{") {
            return serde_json::from_str(&self.literal()?).map_err(|_| Script);
        }
        let mut fields = serde_json::Map::new();
        while !self.eat("}") {
            let quoted = self.0.trim_start().starts_with(['\'', '"']);
            let key = if quoted { self.quoted()? } else { self.name()? };
            self.need(":")?;
            let value = self.value(depth + 1)?;
            if key == "__proto__" || fields.insert(key.into(), value).is_some() {
                return Err(Script);
            }
            if !self.eat(",") {
                self.need("}")?;
                break;
            }
        }
        Ok(fields.into())
    }

    /// One JavaScript literal as JSON text. Two spellings of a number would compare as text.
    pub fn literal(&mut self) -> Result<String, Unsupported> {
        if let Some(name) = self.word(&["true", "false", "null"]) {
            return Ok(name.into());
        }
        let text = self.0.trim_start();
        if text.starts_with(['\'', '"', '`']) {
            return Ok(serde_json::Value::from(self.quoted()?).to_string());
        }
        let len = text
            .find(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '.')))
            .unwrap_or(text.len());
        let number = &text[..len];
        if number == "-0"
            || number.contains('.') && number.ends_with('0')
            || serde_json::from_str::<serde_json::Number>(number).is_err()
        {
            return Err(Script);
        }
        self.0 = &text[len..];
        Ok(number.into())
    }
}
