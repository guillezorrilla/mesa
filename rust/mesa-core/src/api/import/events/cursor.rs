//! Read tokens of the closed grammar. A comment is blank space and a string is taken as written.
use crate::api::Unsupported::{self, Script};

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
