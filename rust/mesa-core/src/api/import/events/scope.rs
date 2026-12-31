//! Names a script gives. One stands for a place in the parsed response, a schema written out in full
//! or a package Mesa has an equivalent of, never for a value.
use super::cursor::Cursor;
use crate::api::Unsupported::{self, Package, Script};

#[derive(Clone, Default)]
pub(super) struct Scope {
    names: Vec<(String, Named)>,
}

#[derive(Clone)]
enum Named {
    Json(String),
    Schema(String),
    Package(&'static str),
}

/// What Mesa has an equivalent of. `v4` is the function itself, taken out of `uuid`.
const PACKAGES: [&str; 4] = ["lodash", "uuid", "moment", "tv4"];
/// Postman gives these without `require`.
const GIVEN: [(&str, &str); 2] = [("_", "lodash"), ("tv4", "tv4")];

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
    fn add(&mut self, name: &str, named: Named) -> Result<(), Unsupported> {
        if self.names.len() >= 32 || self.names.iter().any(|(n, _)| n == name) {
            return Err(Script);
        }
        self.names.push((name.into(), named));
        Ok(())
    }

    /// `const _ = require('lodash')`, or nothing when no package is asked for.
    fn required(c: &mut Cursor<'_>) -> Result<Option<&'static str>, Unsupported> {
        if !c.eat("require") && !c.eat("pm.require") {
            return Ok(None);
        }
        c.need("(")?;
        let name = c.quoted()?;
        let known = PACKAGES.into_iter().find(|known| *known == name);
        c.need(")")?;
        known.map(Some).ok_or(Package)
    }

    /// Before a request there is no response, so only a package can get a name.
    pub fn require(&mut self, c: &mut Cursor<'_>) -> Result<(), Unsupported> {
        if c.eat("{") {
            c.need("v4")?;
            let name = if c.eat(":") { c.name()? } else { "v4" };
            c.need("}")?;
            c.need("=")?;
            return match Self::required(c)? {
                Some("uuid") => self.add(name, Named::Package("v4")),
                _ => Err(Package),
            };
        }
        let name = c.name()?;
        c.need("=")?;
        let package = Self::required(c)?.ok_or(Script)?;
        self.add(name, Named::Package(package))
    }

    /// Whether `name` followed by `call` stands here for that call of a package.
    pub fn calls(&self, c: &mut Cursor<'_>, package: &str, call: &str) -> bool {
        let mut ahead = Cursor(c.0);
        let Ok(name) = ahead.name() else {
            return false;
        };
        let own = self.names.iter().find(|(n, _)| n == name);
        let is = match own {
            Some((_, named)) => matches!(named, Named::Package(p) if *p == package),
            None => GIVEN.contains(&(name, package)),
        };
        let found = is && ahead.eat(call);
        if found {
            c.0 = ahead.0;
        }
        found
    }

    /// A package, a schema or `const body = pm.response.json()`.
    pub fn declare(&mut self, c: &mut Cursor<'_>) -> Result<(), Unsupported> {
        let mut ahead = Cursor(c.0);
        let name = ahead.name();
        if name.is_err() || ahead.eat("=") && (ahead.eat("require") || ahead.eat("pm.require")) {
            return self.require(c);
        }
        let name = c.name()?;
        c.need("=")?;
        const TAKEN: [&str; 9] = [
            "_",
            "tv4",
            "pm",
            "postman",
            "tests",
            "console",
            "JSON",
            "responseBody",
            "responseCode",
        ];
        if TAKEN.contains(&name) {
            return Err(Script);
        }
        let named = if c.0.trim_start().starts_with('{') {
            Named::Schema(c.value(0)?.to_string())
        } else {
            Named::Json(self.json(c)?)
        };
        self.add(name, named)
    }

    /// A schema by its name or written in place.
    pub fn schema(&self, c: &mut Cursor<'_>) -> Result<String, Unsupported> {
        if c.0.trim_start().starts_with('{') {
            return Ok(c.value(0)?.to_string());
        }
        let name = c.name()?;
        let named = self.names.iter().find(|(n, _)| n == name);
        match named {
            Some((_, Named::Schema(schema))) => Ok(schema.clone()),
            _ => Err(Script),
        }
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
            let named = self.names.iter().find(|(n, _)| n == name);
            let Some((_, Named::Json(pointer))) = named else {
                return Err(Script);
            };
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

    /// `_.get(body, 'a.b')`, which gives nothing instead of failing when a part is missing.
    pub fn got(&self, c: &mut Cursor<'_>) -> Result<Option<String>, Unsupported> {
        if !self.calls(c, "lodash", ".get") {
            return Ok(None);
        }
        c.need("(")?;
        let root = self.json(c)?;
        c.need(",")?;
        let path = c.quoted()?;
        if path.contains('[') {
            return Err(Script);
        }
        let pointer = path
            .split('.')
            .try_fold(root, |pointer, key| child(&pointer, key))?;
        c.need(")")?;
        Ok(Some(pointer))
    }

    /// The dotted source of a captured value.
    pub fn source(&self, c: &mut Cursor<'_>) -> Result<String, Unsupported> {
        match self.got(c)? {
            Some(pointer) => dotted(&pointer),
            None => dotted(&self.json(c)?),
        }
    }
}

fn dotted(pointer: &str) -> Result<String, Unsupported> {
    let path = pointer.strip_prefix('/').ok_or(Script)?.replace('/', ".");
    crate::api::hooks::valid_path(&path)
        .then_some(path)
        .ok_or(Script)
}
