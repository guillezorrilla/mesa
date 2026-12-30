//! Translate a closed grammar at import. Never retain a source line or a test label.
use crate::api::{Binding, Check, RunnerHooks, Unsupported, model::scripted};
use Unsupported::{Completion, Package, Script, Visualizer};
use serde_json::Value;

#[derive(Default, Clone)]
pub(super) struct Events {
    pub hooks: RunnerHooks,
    pub checks: Vec<Check>,
}

impl Events {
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
            let lines = match &script["exec"] {
                Value::Array(lines) => lines.as_slice(),
                line @ Value::String(_) => std::slice::from_ref(line),
                _ => return Err(Script),
            };
            if lines.len() > 128 {
                return Err(Script);
            }
            let mut source = String::new();
            for line in lines {
                let text = line.as_str().ok_or(Script)?;
                if source.len() + text.len() > 8192 {
                    return Err(Script);
                }
                source.push_str(text);
                source.push('\n');
            }
            let mut cursor = Cursor(&source);
            let mut lodash = false;
            while !cursor.0.trim().is_empty() {
                match event["listen"].as_str() {
                    Some("prerequest") if self.hooks.input.is_none() => {
                        cursor.need("pm.variables.set")?;
                        cursor.need("(")?;
                        let name = cursor.quoted()?.into();
                        cursor.need(",")?;
                        cursor.need("pm.iterationData.get")?;
                        cursor.need("(")?;
                        let source = cursor.quoted()?.into();
                        cursor.need(")")?;
                        cursor.need(")")?;
                        self.hooks.input = Some(Binding { name, source });
                    }
                    Some("test") => self.post(&mut cursor, &mut lodash)?,
                    _ => return Err(Script),
                }
                if !cursor.eat(";") && !cursor.0.trim().is_empty() {
                    return Err(Script);
                }
                if !self.hooks.valid() || self.checks.len() > 32 {
                    return Err(Script);
                }
            }
        }
        Ok(())
    }

    fn post(&mut self, c: &mut Cursor<'_>, lodash: &mut bool) -> Result<(), Unsupported> {
        if c.eat("const") {
            if !c.eat("_")
                || !c.eat("=")
                || !c.eat("require")
                || !c.eat("(")
                || c.quoted()? != "lodash"
                || !c.eat(")")
                || *lodash
            {
                return Err(Package);
            }
            *lodash = true;
        } else if c.eat("pm.require") || c.eat("require") {
            return Err(Package);
        } else if c.eat("pm.visualizer.set") {
            if !c.eat("(")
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
        } else if c.eat("pm.variables.set") || c.eat("pm.collectionVariables.set") {
            if self.hooks.output.is_some() {
                return Err(Script);
            }
            c.need("(")?;
            let name = c.quoted()?.into();
            c.need(",")?;
            let source = if *lodash && c.eat("_.get") {
                c.need("(")?;
                c.need("pm.response.json()")?;
                c.need(",")?;
                let path = c.quoted()?;
                c.need(")")?;
                path
            } else {
                c.need("pm.response.json().")?;
                let key = c.0.split_once(')').ok_or(Script)?.0;
                c.0 = &c.0[key.len()..];
                if key.contains('-') {
                    return Err(Script);
                }
                key.trim()
            };
            c.need(")")?;
            self.hooks.output = Some(Binding {
                name,
                source: source.into(),
            });
        } else {
            c.need("pm.test")?;
            c.need("(")?;
            c.quoted()?;
            c.need(",")?;
            let function = c.eat("function");
            c.need("(")?;
            let asynchronous = c.eat("done");
            c.need(")")?;
            if !function {
                c.need("=>")?;
            }
            c.need("{")?;
            if !c.eat("pm.response.to.have.status") {
                c.need("pm.expect(pm.response.code).to.equal")?;
            }
            c.need("(")?;
            let status = c.number()?;
            if !(100..=599).contains(&status) {
                return Err(Script);
            }
            self.checks.push(Check::Status(status));
            c.need(")")?;
            if asynchronous {
                c.need(";")?;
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
                    return Err(Completion);
                }
            }
            c.eat(";");
            c.need("}")?;
            c.need(")")?;
        }
        Ok(())
    }
}

struct Cursor<'a>(&'a str);
impl<'a> Cursor<'a> {
    fn eat(&mut self, token: &str) -> bool {
        if let Some(rest) = self.0.trim_start().strip_prefix(token) {
            self.0 = rest;
            return true;
        }
        false
    }
    fn need(&mut self, token: &str) -> Result<(), Unsupported> {
        self.eat(token).then_some(()).ok_or(Script)
    }
    fn quoted(&mut self) -> Result<&'a str, Unsupported> {
        let quote = if self.eat("'") {
            '\''
        } else {
            self.need("\"")?;
            '"'
        };
        let (text, rest) = self.0.split_once(quote).ok_or(Script)?;
        if text.contains(['\\', '\r', '\n']) {
            return Err(Script);
        }
        self.0 = rest;
        Ok(text)
    }
    fn number(&mut self) -> Result<u16, Unsupported> {
        let value = self.0.trim_start();
        let len = value.bytes().take_while(u8::is_ascii_digit).count();
        if len > 1 && value.starts_with('0') {
            return Err(Script);
        }
        self.0 = &value[len..];
        value[..len].parse().map_err(|_| Script)
    }
}
