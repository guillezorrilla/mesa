//! Translate a closed grammar at import. Never retain a source line or a test label.
use crate::api::{Binding, Check, Fixed, RunnerHooks, Unsupported, model::scripted};
use Unsupported::{Completion, Package, Script, Visualizer};
use cursor::Cursor;
use scope::Scope;
use serde_json::Value;

mod assertion;
mod control;
mod cursor;
mod scope;

const SETTERS: [&str; 6] = [
    "pm.environment.set",
    "pm.collectionVariables.set",
    "pm.globals.set",
    "pm.variables.set",
    "postman.setEnvironmentVariable",
    "postman.setGlobalVariable",
];

#[derive(Default, Clone)]
pub(super) struct Events {
    pub hooks: RunnerHooks,
    pub checks: Vec<Check>,
}

/// Whether an assertion stands here outside a test.
fn asserts(c: &Cursor<'_>) -> bool {
    let rest = c.0.trim_start();
    rest.starts_with("pm.expect") || rest.starts_with("pm.response.to")
}

impl Events {
    pub fn expansion_bytes(&self) -> usize {
        let hooks = if self.hooks.empty() {
            0
        } else {
            let sets = self.hooks.sets.iter();
            let jumps = self.hooks.jumps.iter().map(|jump| {
                128 + jump.to.as_ref().map_or(0, String::len) + jump.when.as_ref().map_or(0, size)
            });
            512 + 384 * (self.hooks.saves.len() + self.hooks.skips.len())
                + sets.map(|s| 128 + s.value.len()).sum::<usize>()
                + jumps.sum::<usize>()
        };
        fn size(check: &Check) -> usize {
            32 + match check {
                Check::Not(inner) => size(inner),
                Check::JsonCompare { pointer, .. } => 64 + pointer.len(),
                Check::JsonEquals { pointer, equals } => pointer.len() + equals.len(),
                Check::JsonContains { pointer, contains } => pointer.len() + contains.len(),
                Check::JsonMatches {
                    pointer: at,
                    pattern,
                    ..
                }
                | Check::HeaderMatches {
                    name: at, pattern, ..
                } => at.len() + pattern.len(),
                Check::JsonSchema { pointer, schema } => pointer.len() + schema.len(),
                Check::JsonPointer(text) | Check::StatusIn(text) | Check::BodyContains(text) => {
                    text.len()
                }
                Check::JsonType { pointer, .. } => pointer.len(),
                Check::Header { name, equals: text }
                | Check::HeaderContains {
                    name,
                    contains: text,
                } => name.len() + text.len(),
                Check::Status(_) | Check::WithinMs(_) => 0,
            }
        }
        self.checks
            .iter()
            .fold(hooks, |bytes, check| bytes + size(check))
    }

    pub fn inherit(&self, node: &Value) -> Self {
        let mut result = self.clone();
        if result.hooks.blocked.is_some() || !scripted(node) {
            return result;
        }
        if let Err(reason) = result.read(node) {
            return Self {
                hooks: RunnerHooks {
                    blocked: Some(reason),
                    ..Default::default()
                },
                checks: vec![],
            };
        }
        result
    }

    fn read(&mut self, node: &Value) -> Result<(), Unsupported> {
        if crate::api::model::other_script(node) {
            return Err(Script);
        }
        let events = node["event"].as_array().ok_or(Script)?;
        if events.len() > 16 {
            return Err(Script);
        }
        for event in events {
            if event["disabled"] == true || event["script"]["disabled"] == true {
                continue;
            }
            let script = &event["script"];
            if script.get("src").is_some()
                || script.get("type").is_some_and(|t| t != "text/javascript")
            {
                return Err(Script);
            }
            let mut joined = String::new();
            let source = match &script["exec"] {
                Value::String(text) if text.len() <= 8192 => text.as_str(),
                Value::Array(lines) if lines.len() <= 128 => {
                    for (index, line) in lines.iter().enumerate() {
                        let text = line.as_str().ok_or(Script)?;
                        if index > 0 {
                            joined.push('\n');
                        }
                        if joined.len() + text.len() > 8192 {
                            return Err(Script);
                        }
                        joined.push_str(text);
                    }
                    &joined
                }
                _ => return Err(Script),
            };
            // Count CRLF once alongside JavaScript's single-character line terminators.
            let normalized = source.replace("\r\n", "\n");
            if normalized.split_terminator(cursor::line_end).count() > 128 {
                return Err(Script);
            }
            let source = cursor::uncommented(source).ok_or(Script)?;
            let mut cursor = Cursor(&source);
            let mut scope = Scope::default();
            let mut asserted = false;
            while cursor.eat(";") {}
            while !cursor.done() {
                let bare = asserts(&cursor);
                let jumps = self.hooks.jumps.len();
                match event["listen"].as_str() {
                    Some("prerequest") => self.before(&mut cursor, &mut scope)?,
                    Some("test") => self.after(&mut cursor, &mut scope)?,
                    _ => return Err(Script),
                }
                // An assertion that fails ends a script, so what follows it may not run.
                let late = asserted && self.hooks.jumps.len() > jumps;
                if late || !cursor.end() || !self.hooks.valid() {
                    return Err(Script);
                }
                asserted |= bare;
            }
        }
        Ok(())
    }

    fn before(&mut self, c: &mut Cursor<'_>, scope: &mut Scope) -> Result<(), Unsupported> {
        if logged(c, scope)? {
            return Ok(());
        }
        if c.word(&["const", "let", "var"]).is_some() {
            return scope.require(c);
        }
        if let Some(rules) = control::skips(c)? {
            self.hooks.skips.extend(rules);
            return Ok(());
        }
        // Values are set before the skips are read, so one set after them would come too early.
        if !self.hooks.skips.is_empty() {
            return Err(Script);
        }
        let setter = c.word(&SETTERS).ok_or(Script)?;
        c.need("(")?;
        let name: String = c.quoted()?.into();
        c.need(",")?;
        if c.eat("pm.iterationData.get") {
            if setter != "pm.variables.set" || self.hooks.input.is_some() {
                return Err(Script);
            }
            c.need("(")?;
            let source = c.quoted()?.into();
            c.need(")")?;
            self.hooks.input = Some(Binding { name, source });
        } else {
            let value = fixed(c, scope)?;
            // The last one wins, as in a script.
            self.hooks.sets.retain(|set| set.name != name);
            self.hooks.sets.push(Fixed { name, value });
        }
        c.need(")")
    }

    fn after(&mut self, c: &mut Cursor<'_>, scope: &mut Scope) -> Result<(), Unsupported> {
        if self.shared(c, scope)? {
            return Ok(());
        }
        if c.eat("pm.require") || c.eat("require") {
            return Err(Package);
        }
        if c.eat("pm.visualizer.set") {
            if self.hooks.show_status
                || !c.eat("(")
                || c.quoted()? != "{{status}}"
                || !c.eat(",")
                || !c.eat("{")
                || !c.eat("status")
                || !c.eat(":")
                || !c.eat("pm.response.code")
                || !c.eat("}")
                || !c.eat(")")
            {
                return Err(Visualizer);
            }
            self.hooks.show_status = true;
            return Ok(());
        }
        if c.eat("tests[") {
            c.quoted()?;
            c.need("]")?;
            c.need("=")?;
            let check = assertion::legacy(c, scope)?;
            return self.check(check);
        }
        if asserts(c) {
            return assertion::read(c, scope)?
                .into_iter()
                .try_for_each(|check| self.check(check));
        }
        self.test(c, scope)
    }

    fn check(&mut self, check: Check) -> Result<(), Unsupported> {
        if self.checks.len() >= 32 {
            return Err(Script);
        }
        self.checks.push(check);
        Ok(())
    }

    /// Statements that read the same inside a test and outside one.
    fn shared(&mut self, c: &mut Cursor<'_>, scope: &mut Scope) -> Result<bool, Unsupported> {
        if c.word(&["const", "let", "var"]).is_some() {
            scope.declare(c)?;
            return Ok(true);
        }
        if logged(c, scope)? {
            return Ok(true);
        }
        if let Some(rules) = control::jumps(c, scope)? {
            self.hooks.jumps.extend(rules);
            return Ok(true);
        }
        if c.word(&SETTERS).is_none() {
            return Ok(false);
        }
        c.need("(")?;
        let name: String = c.quoted()?.into();
        c.need(",")?;
        let source = scope.source(c)?;
        c.need(")")?;
        if self.hooks.captures().any(|saved| saved.name == name) {
            return Err(Script);
        }
        let binding = Binding { name, source };
        if self.hooks.output.is_none() {
            self.hooks.output = Some(binding);
        } else {
            self.hooks.saves.push(binding);
        }
        Ok(true)
    }

    fn test(&mut self, c: &mut Cursor<'_>, scope: &Scope) -> Result<(), Unsupported> {
        c.need("pm.test")?;
        if c.eat(".skip") {
            // Postman runs none of it. It must still be read, to know where it ends.
            let mut skipped = Self::default();
            return skipped.body(c, scope);
        }
        self.body(c, scope)
    }

    fn body(&mut self, c: &mut Cursor<'_>, scope: &Scope) -> Result<(), Unsupported> {
        c.need("(")?;
        c.quoted()?;
        c.need(",")?;
        let function = c.word(&["function"]).is_some();
        let bare = !function && c.word(&["done"]).is_some();
        let mut asynchronous = bare;
        if !bare {
            c.need("(")?;
            asynchronous = c.eat("done");
            c.need(")")?;
        }
        if !function {
            c.need("=>")?;
        }
        if !function && !asynchronous && !c.0.trim_start().starts_with('{') {
            for check in assertion::read(c, scope)? {
                self.check(check)?;
            }
            return c.need(")");
        }
        c.need("{")?;
        // A name declared in a test ends with it.
        let mut scope = scope.clone();
        let before = self.checks.len();
        loop {
            if asynchronous && self.completed(c)? {
                break;
            }
            if c.0.trim_start().starts_with('}') {
                if asynchronous {
                    return Err(Completion);
                }
                break;
            }
            let jumps = self.hooks.jumps.len();
            if self.shared(c, &mut scope)? {
                // A failed assertion before it would have ended the test.
                if self.hooks.jumps.len() > jumps && self.checks.len() > before {
                    return Err(Script);
                }
            } else {
                for check in assertion::read(c, &scope)? {
                    self.check(check)?;
                }
            }
            if !c.end() {
                return Err(if asynchronous { Completion } else { Script });
            }
        }
        // A test that asserts nothing would pass here without saying so.
        if self.checks.len() == before {
            return Err(Script);
        }
        c.need("}")?;
        c.need(")")
    }

    /// The end of an asynchronous test: `done()`, at once or after a constant delay.
    fn completed(&mut self, c: &mut Cursor<'_>) -> Result<bool, Unsupported> {
        if c.eat("setTimeout") {
            c.need("(")?;
            c.need("done")?;
            c.need(",")?;
            let delay = c.number()?;
            if delay > 1000 - self.hooks.wait_ms {
                return Err(Completion);
            }
            self.hooks.wait_ms += delay;
            c.need(")")?;
        } else if !c.eat("done()") {
            return Ok(false);
        }
        if !c.end() || !c.0.trim_start().starts_with('}') {
            return Err(Completion);
        }
        Ok(true)
    }
}

/// A literal, or one of the generated values Mesa also has.
fn fixed(c: &mut Cursor<'_>, scope: &Scope) -> Result<String, Unsupported> {
    if scope.calls(c, "uuid", ".v4()") || scope.calls(c, "v4", "()") {
        return Ok("{{$guid}}".into());
    }
    if scope.calls(c, "moment", "().toISOString()") {
        return Ok("{{$isoTimestamp}}".into());
    }
    if scope.calls(c, "moment", "().unix()") {
        return Ok("{{$timestamp}}".into());
    }
    if c.eat("pm.variables.replaceIn(") {
        let value = c.quoted()?.to_owned();
        c.need(")")?;
        // Any other template would read variables this script could have changed.
        return value.starts_with("{{$").then_some(value).ok_or(Script);
    }
    if c.eat("new Date().toISOString()") {
        return Ok("{{$isoTimestamp}}".into());
    }
    if c.eat("Math.floor(Date.now()") {
        c.need("/")?;
        if c.number()? != 1000 {
            return Err(Script);
        }
        c.need(")")?;
        return Ok("{{$timestamp}}".into());
    }
    let literal = c.literal()?;
    let value = match serde_json::from_str(&literal) {
        Ok(Value::String(text)) => text,
        Ok(Value::Null) | Err(_) => return Err(Script),
        Ok(_) => literal,
    };
    (!value.contains("{{")).then_some(value).ok_or(Script)
}

/// `console.log` changes nothing. Its arguments must be plain, as a call in one could.
fn logged(c: &mut Cursor<'_>, scope: &Scope) -> Result<bool, Unsupported> {
    if c.word(&[
        "console.log",
        "console.info",
        "console.warn",
        "console.error",
    ])
    .is_none()
    {
        return Ok(false);
    }
    c.need("(")?;
    loop {
        let plain = c.eat("pm.response.text()")
            || c.word(&[
                "pm.response.code",
                "pm.response.responseTime",
                "responseBody",
            ])
            .is_some();
        // A path could throw in Postman, which would end the script there.
        if !plain && c.quoted().is_err() && !scope.json(c)?.is_empty() {
            return Err(Script);
        }
        if !c.eat(",") {
            break;
        }
    }
    c.need(")")?;
    Ok(true)
}

#[test]
fn inherited_field_paths_count_toward_the_expansion_limit() {
    let events = Events::default().inherit(&serde_json::json!({
        "event":[{"listen":"test","script":{"exec":"pm.test('flag', () => { pm.expect(pm.response.json().flags.enabled).to.eql(false); });"}}]
    }));
    let inherited = events.inherit(&serde_json::json!({"request":"https://example.invalid"}));
    let mut budget = super::Budget::default();
    budget.request(super::EXPANSION_LIMIT - 32).unwrap();
    assert!(budget.request(inherited.expansion_bytes()).is_err());
}
