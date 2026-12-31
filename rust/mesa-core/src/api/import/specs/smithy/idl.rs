//! The Smithy interface language, read into the JSON model. It takes what an HTTP binding needs and
//! refuses a file it cannot follow, naming the line.
use super::super::{Object, Value, json};
use super::tokens::{Token, tokens};
use std::collections::{HashMap, HashSet};

const DEEPEST: usize = 64;
const SIMPLE: [&str; 14] = [
    "blob",
    "boolean",
    "string",
    "byte",
    "short",
    "integer",
    "long",
    "float",
    "double",
    "bigInteger",
    "bigDecimal",
    "timestamp",
    "document",
    "intEnum",
];

/// Whether the first statement is one of this language.
pub(in crate::api::import::specs) fn written(source: &str) -> bool {
    let first = source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("//"))
        .unwrap_or_default();
    first.starts_with("$version") && first.contains(':')
        || first
            .strip_prefix("namespace ")
            .is_some_and(|name| !name.contains([';', '{', ':']))
}

struct Reader {
    tokens: Vec<(usize, Token)>,
    at: usize,
    namespace: String,
    used: HashMap<String, String>,
    shapes: Object,
    applied: Vec<(String, Object)>,
}

type Read<T> = Result<T, String>;

fn reader(source: &str) -> Read<Reader> {
    let mut reader = Reader {
        tokens: tokens(source)?,
        at: 0,
        namespace: String::new(),
        used: HashMap::new(),
        shapes: Object::new(),
        applied: vec![],
    };
    while reader.peek().is_some() {
        reader.statement()?;
    }
    Ok(reader)
}

pub(in crate::api::import::specs) fn parse(source: &str) -> Read<Value> {
    model(vec![reader(source)?])
}

/// Files that share a namespace or use one another's are one model, as Smithy's tools read a
/// folder. A file nothing links to, or that cannot be read, is left to be read alone.
pub(in crate::api::import::specs) fn models<'a>(
    files: impl Iterator<Item = (&'a str, &'a str)>,
) -> Vec<(Vec<&'a str>, Read<Value>)> {
    type Group<'a> = (HashSet<String>, Vec<(&'a str, Reader)>);
    let mut groups: Vec<Group> = vec![];
    for (name, source) in files.filter(|(_, source)| written(source.trim_start_matches('\u{feff}')))
    {
        let Ok(found) = reader(source.trim_start_matches('\u{feff}')) else {
            continue;
        };
        let space = |id: &String| id.split('#').next().unwrap_or_default().to_owned();
        let mut spaces: HashSet<String> = found.used.values().map(space).collect();
        // The language's own namespaces join nothing.
        spaces.retain(|name| !name.starts_with("smithy.") && !name.starts_with("aws."));
        spaces.insert(found.namespace.clone());
        let mut members = vec![(name, found)];
        let mut apart = vec![];
        for (names, group) in groups {
            if names.is_disjoint(&spaces) {
                apart.push((names, group));
            } else {
                spaces.extend(names);
                members.splice(0..0, group);
            }
        }
        apart.push((spaces, members));
        groups = apart;
    }
    groups
        .into_iter()
        .filter(|(_, members)| members.len() > 1)
        .map(|(_, members)| {
            let (names, readers) = members.into_iter().unzip();
            (names, model(readers))
        })
        .collect()
}

fn model(readers: Vec<Reader>) -> Read<Value> {
    let mut shapes = Object::new();
    let mut applied = vec![];
    for reader in readers {
        for (id, shape) in reader.shapes {
            if shapes.contains_key(&id) {
                return Err(format!("Two of these Smithy files declare {id}."));
            }
            shapes.insert(id, shape);
        }
        applied.extend(reader.applied);
    }
    // A name without a namespace is one of these files, or else of the prelude.
    let known: HashSet<String> = shapes.keys().cloned().collect();
    shapes.values_mut().for_each(|shape| settle(shape, &known));
    for (id, traits) in applied {
        let (id, member) = id
            .split_once('$')
            .map_or((id.as_str(), None), |(a, b)| (a, Some(b)));
        let Some(shape) = shapes.get_mut(id) else {
            continue;
        };
        let node = match member {
            Some(member) => &mut shape["members"][member],
            None => shape,
        };
        if node.is_object() {
            for (key, value) in traits {
                node["traits"][key] = value;
            }
        }
    }
    Ok(json!({"smithy":"2.0","shapes":shapes}))
}

/// Point a target these files do not declare to the shape every model has.
fn settle(node: &mut Value, known: &HashSet<String>) {
    match node {
        Value::Object(fields) => {
            for (key, value) in fields {
                if key == "traits" {
                    continue;
                }
                match value {
                    Value::String(id) if key == "target" && !known.contains(id) => {
                        let name = id.rsplit_once('#').map_or(id.as_str(), |(_, name)| name);
                        *id = format!("smithy.api#{name}");
                    }
                    value => settle(value, known),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| settle(item, known)),
        _ => {}
    }
}

impl Reader {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at).map(|(_, token)| token)
    }

    fn fail<T>(&self) -> Read<T> {
        let last = self.tokens.len().saturating_sub(1);
        let line = self
            .tokens
            .get(self.at.min(last))
            .map_or(1, |(line, _)| *line);
        Err(format!("Cannot read line {line} of this Smithy file."))
    }

    fn sign(&mut self, sign: char) -> bool {
        let found = self.peek() == Some(&Token::Sign(sign));
        self.at += usize::from(found);
        found
    }

    fn need(&mut self, sign: char) -> Read<()> {
        if self.sign(sign) { Ok(()) } else { self.fail() }
    }

    fn word(&mut self) -> Read<String> {
        match self.peek().cloned() {
            Some(Token::Word(word)) => {
                self.at += 1;
                Ok(word)
            }
            _ => self.fail(),
        }
    }

    fn eat(&mut self, word: &str) -> bool {
        let found = matches!(self.peek(), Some(Token::Word(w)) if w == word);
        self.at += usize::from(found);
        found
    }

    fn id(&self, name: &str) -> String {
        if name.contains('#') {
            return name.into();
        }
        let (shape, member) = name.split_once('$').map_or((name, ""), |(a, b)| (a, b));
        let id = self
            .used
            .get(shape)
            .cloned()
            .unwrap_or_else(|| format!("{}#{shape}", self.namespace));
        if member.is_empty() {
            id
        } else {
            format!("{id}${member}")
        }
    }

    fn trait_id(&self, name: &str) -> String {
        if name.contains('#') {
            return name.into();
        }
        let used = self.used.get(name).cloned();
        used.unwrap_or_else(|| format!("smithy.api#{name}"))
    }

    fn target(&mut self) -> Read<Value> {
        let name = self.word()?;
        Ok(json!({"target":self.id(&name)}))
    }

    /// A value: text, a number, a list, a map or a name.
    fn node(&mut self, depth: usize) -> Read<Value> {
        if depth > DEEPEST {
            return Err("This Smithy file has values nested too deeply.".into());
        }
        if self.sign('[') {
            let mut items = vec![];
            while !self.sign(']') {
                items.push(self.node(depth + 1)?);
            }
            return Ok(Value::Array(items));
        }
        if self.sign('{') {
            return self.pairs('}', depth);
        }
        let value = match self.peek() {
            Some(Token::Text(text)) => json!(text),
            Some(Token::Number(number)) => match serde_json::from_str(number) {
                Ok(number) => number,
                Err(_) => return self.fail(),
            },
            Some(Token::Word(word)) => match word.as_str() {
                "true" => json!(true),
                "false" => json!(false),
                "null" => Value::Null,
                other => json!(other),
            },
            _ => return self.fail(),
        };
        self.at += 1;
        Ok(value)
    }

    fn pairs(&mut self, close: char, depth: usize) -> Read<Value> {
        let mut fields = Object::new();
        while !self.sign(close) {
            let key = match self.peek().cloned() {
                Some(Token::Word(key) | Token::Text(key)) => key,
                _ => return self.fail(),
            };
            self.at += 1;
            self.need(':')?;
            fields.insert(key, self.node(depth + 1)?);
        }
        Ok(Value::Object(fields))
    }

    fn traits(&mut self) -> Read<Object> {
        let mut found = Object::new();
        let mut docs: Vec<String> = vec![];
        loop {
            if let Some(Token::Doc(line)) = self.peek() {
                docs.push(line.clone());
                self.at += 1;
                continue;
            }
            if !self.sign('@') {
                break;
            }
            let name = self.word()?;
            let mut value = json!({});
            if self.sign('(') {
                let named = matches!(self.tokens.get(self.at + 1), Some((_, Token::Sign(':'))));
                if named || self.peek() == Some(&Token::Sign(')')) {
                    value = self.pairs(')', 0)?;
                } else {
                    value = self.node(0)?;
                    self.need(')')?;
                }
            }
            found.insert(self.trait_id(&name), value);
        }
        if !docs.is_empty() {
            found.insert("smithy.api#documentation".into(), json!(docs.join(" ")));
        }
        Ok(found)
    }

    /// `for Resource` and `with [Mixin]`, then the members in braces.
    fn structure(&mut self, kind: &str) -> Read<Value> {
        if self.eat("for") {
            self.word()?;
        }
        let mut mixins = vec![];
        if self.eat("with") {
            self.need('[')?;
            while !self.sign(']') {
                mixins.push(self.target()?);
            }
        }
        let mut members = Object::new();
        self.need('{')?;
        loop {
            let traits = self.traits()?;
            if self.sign('}') {
                break;
            }
            // `$name` takes its type from the resource, which is an identifier and so text.
            let elided = self.sign('$');
            let name = self.word()?;
            let mut member = if elided || kind == "enum" {
                json!({"target":"smithy.api#String"})
            } else {
                self.need(':')?;
                self.target()?
            };
            member["traits"] = Value::Object(traits);
            if self.sign('=') {
                let value = self.node(0)?;
                let given = if kind == "enum" {
                    "enumValue"
                } else {
                    "default"
                };
                member["traits"][format!("smithy.api#{given}")] = value;
            }
            members.insert(name, member);
        }
        Ok(json!({"type":kind,"members":members,"mixins":mixins}))
    }

    fn operation(&mut self, name: &str) -> Read<Value> {
        let mut shape = json!({"type":"operation"});
        if self.eat("with") {
            self.node(0)?;
        }
        self.need('{')?;
        while !self.sign('}') {
            let field = self.word()?;
            self.need(':')?;
            if self.sign('=') {
                // A structure written in place gets the name Smithy gives it.
                let traits = self.traits()?;
                let mut inline = self.structure("structure")?;
                inline["traits"] = Value::Object(traits);
                let suffix = if field == "input" { "Input" } else { "Output" };
                let id = self.id(&format!("{name}{suffix}"));
                shape[field] = json!({"target":id});
                self.shapes.insert(id, inline);
            } else if field == "input" || field == "output" {
                shape[field] = self.target()?;
            } else {
                self.node(0)?;
            }
        }
        Ok(shape)
    }

    fn statement(&mut self) -> Read<()> {
        if self.sign('$') {
            self.word()?;
            self.need(':')?;
            self.node(0)?;
            return Ok(());
        }
        let traits = self.traits()?;
        if self.peek().is_none() {
            return Ok(());
        }
        let kind = self.word()?;
        match kind.as_str() {
            "namespace" => {
                self.namespace = self.word()?;
                return Ok(());
            }
            "use" => {
                let id = self.word()?;
                let name = id.rsplit_once('#').map_or(id.as_str(), |(_, name)| name);
                self.used.insert(name.into(), id.clone());
                return Ok(());
            }
            "metadata" => {
                if !matches!(self.peek(), Some(Token::Word(_) | Token::Text(_))) {
                    return self.fail();
                }
                self.at += 1;
                self.need('=')?;
                self.node(0)?;
                return Ok(());
            }
            "apply" => {
                let name = self.word()?;
                let block = self.sign('{');
                let traits = self.traits()?;
                if block {
                    self.need('}')?;
                }
                let id = self.id(&name);
                self.applied.push((id, traits));
                return Ok(());
            }
            _ => {}
        }
        let name = self.word()?;
        let mut shape = match kind.as_str() {
            "structure" | "union" | "enum" => self.structure(&kind)?,
            "list" | "set" | "map" => {
                let mut shape = self.structure(&kind)?;
                shape["member"] = shape["members"]["member"].take();
                shape
            }
            "operation" => self.operation(&name)?,
            "service" | "resource" => {
                if self.eat("with") {
                    self.node(0)?;
                }
                self.node(0)?;
                json!({"type":kind})
            }
            "intEnum" => {
                self.node_or_members()?;
                json!({"type":"intEnum"})
            }
            simple if SIMPLE.contains(&simple) => {
                if self.eat("with") {
                    self.node(0)?;
                }
                json!({"type":simple})
            }
            _ => return self.fail(),
        };
        shape["traits"] = Value::Object(traits);
        let id = self.id(&name);
        self.shapes.insert(id, shape);
        Ok(())
    }

    fn node_or_members(&mut self) -> Read<()> {
        self.structure("enum").map(|_| ())
    }
}
