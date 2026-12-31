//! Names a script gives to its parsed response. Each stands for a JSON pointer, never for a value.
use super::cursor::Cursor;
use crate::api::Unsupported::{self, Package, Script};

#[derive(Clone, Default)]
pub(super) struct Scope {
    lodash: bool,
    names: Vec<(String, String)>,
}

/// One step into a JSON value. JavaScript answers some names itself, so those are no field.
pub(super) fn child(pointer: &str, key: &str) -> Result<String, Unsupported> {
    const BUILT_IN: [&str; 7] = [
        "__proto__",
        "constructor",
        "hasOwnProperty",
        "length",
        "prototype",
        "toString",
        "valueOf",
    ];
    if key.is_empty()
        || key.len() > 64
        || pointer.len() + key.len() > 256
        || key.contains(['.', '~', '/'])
        || key.chars().any(char::is_control)
        || BUILT_IN.contains(&key)
        || crate::decisions::guardrail::patterns::secret_in(key.as_bytes()).is_some()
    {
        return Err(Script);
    }
    Ok(format!("{pointer}/{key}"))
}

impl Scope {
    /// `const _ = require('lodash')` or `const body = pm.response.json()`.
    pub fn declare(&mut self, c: &mut Cursor<'_>) -> Result<(), Unsupported> {
        let name = c.name()?;
        c.need("=")?;
        if c.eat("require") || c.eat("pm.require") {
            if name != "_" || self.lodash || !c.eat("(") || c.quoted()? != "lodash" || !c.eat(")") {
                return Err(Package);
            }
            self.lodash = true;
            return Ok(());
        }
        const TAKEN: [&str; 8] = [
            "_",
            "pm",
            "postman",
            "tests",
            "console",
            "JSON",
            "responseBody",
            "responseCode",
        ];
        if TAKEN.contains(&name)
            || self.names.len() >= 32
            || self.names.iter().any(|(n, _)| n == name)
        {
            return Err(Script);
        }
        let pointer = self.json(c)?;
        self.names.push((name.into(), pointer));
        Ok(())
    }

    /// The parsed response or a name for it, then any path into it.
    pub fn json(&self, c: &mut Cursor<'_>) -> Result<String, Unsupported> {
        let mut pointer = if c.eat("pm.response.json()")
            || c.eat("JSON.parse(responseBody)")
            || c.eat("JSON.parse(pm.response.text())")
        {
            String::new()
        } else {
            let name = c.name()?;
            let (_, pointer) = self.names.iter().find(|(n, _)| n == name).ok_or(Script)?;
            pointer.clone()
        };
        loop {
            // A chained assertion follows a closing bracket, so a dot here is always a field.
            if c.at_length() {
                return Ok(pointer);
            }
            if c.eat(".") {
                pointer = child(&pointer, c.name()?)?;
            } else if c.eat("[") {
                let index;
                let key = if c.0.trim_start().starts_with(|c: char| c.is_ascii_digit()) {
                    index = c.number()?.to_string();
                    &index
                } else {
                    c.quoted()?
                };
                pointer = child(&pointer, key)?;
                c.need("]")?;
            } else {
                return Ok(pointer);
            }
        }
    }

    /// The dotted source of a captured value.
    pub fn source(&self, c: &mut Cursor<'_>) -> Result<String, Unsupported> {
        if self.lodash && c.eat("_.get") {
            c.need("(")?;
            let root = self.json(c)?;
            c.need(",")?;
            let pointer = c
                .quoted()?
                .split('.')
                .try_fold(root, |pointer, key| child(&pointer, key))?;
            c.need(")")?;
            return dotted(&pointer);
        }
        dotted(&self.json(c)?)
    }
}

fn dotted(pointer: &str) -> Result<String, Unsupported> {
    let path = pointer.strip_prefix('/').ok_or(Script)?.replace('/', ".");
    crate::api::hooks::valid_path(&path)
        .then_some(path)
        .ok_or(Script)
}
