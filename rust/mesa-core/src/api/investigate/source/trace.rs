//! Follows one request to the assertion on its own response.
use super::lex::Language;
use super::outline::{Source, plain};
use super::requests::Request;
use super::status::{asserting, keyed, member, negative, only, required};

#[derive(Clone, Copy, PartialEq)]
enum Role {
    /// A request that is built and not yet sent.
    Request,
    Response,
    Status,
}

/// What the members and calls after a response read.
enum Reading {
    Asserts(u16),
    Status(usize),
    Body,
    Response,
}

struct Trace<'s, 'a> {
    source: &'s Source<'a>,
    names: Vec<(&'a str, Role, usize)>,
}

pub(super) fn status(source: &Source, request: &Request) -> Option<u16> {
    let home = source.statement[request.at];
    let mut trace = Trace {
        source,
        names: Vec::new(),
    };
    let sent = !request.built || trace.passed_on(request.at);
    match trace.follow(request.end) {
        Reading::Asserts(status) => return Some(status),
        Reading::Status(at) => {
            if let Some(status) = required(source, home, at) {
                return Some(status);
            }
            trace.assign(home, Role::Status);
        }
        Reading::Response if sent => trace.assign(home, Role::Response),
        Reading::Response => trace.assign(home, Role::Request),
        Reading::Body => {}
    }
    let end = source.blocks[trace.scope(home)].tokens.end;
    for next in home + 1..source.statements.len() {
        let head = source.statements[next].head;
        trace.names.retain(|&(_, _, until)| head < until);
        if source.expired() || head >= end || trace.names.is_empty() {
            break;
        }
        if source.statements[next].head > request.at {
            if let Some(status) = trace.asserted(next) {
                return Some(status);
            }
            trace.rename(next);
        }
    }
    None
}

impl<'a> Trace<'_, 'a> {
    /// The block its names live in: a Python name outlives the `with` or `if` that sets it.
    fn scope(&self, statement: usize) -> usize {
        let mut block = self.source.statements[statement].block;
        while self.source.language == Language::Python
            && let Some(owner) = self.source.blocks[block].owner
        {
            let head = self.source.statements[owner].head;
            let word = match self.source.word(head) {
                Some("async") => self.source.word(head + 1),
                word => word,
            };
            if !matches!(word, Some("with" | "if" | "for" | "try" | "else")) {
                break;
            }
            block = self.source.statements[owner].block;
        }
        block
    }

    fn role(&self, at: usize) -> Option<Role> {
        let word = self.source.word(at)?;
        let (_, role, _) = self
            .names
            .iter()
            .rev()
            .find(|(name, _, until)| *name == word && at < *until)?;
        let own = !self.source.follows(at, &["."])
            || (at > 1 && matches!(self.source.before(at - 1), Some("this" | "self")));
        // A key is not the variable of the same name.
        (own && !self.source.is(at + 1, ":")).then_some(*role)
    }

    /// Reads what follows the expression that ends at `at`.
    fn follow(&mut self, mut at: usize) -> Reading {
        let source = self.source;
        let (mut expected, mut body) = (false, false);
        loop {
            if source.is(at + 1, ")") && source.is(at + 2, ".") {
                let Some(open) = (0..=at)
                    .rev()
                    .find(|&open| source.is(open, "(") && source.close(open) == at + 1)
                else {
                    break;
                };
                match source.before(open).map(plain).as_deref() {
                    None | Some("await" | "perform") => {}
                    Some("expect" | "assertthat") => expected = true,
                    Some(_) => break,
                }
                at += 1;
                continue;
            }
            let Some(name) = source.word(at + 2).filter(|_| source.is(at + 1, ".")) else {
                break;
            };
            let open = Some(at + 3).filter(|open| source.is(*open, "("));
            at = open.map_or(at + 2, |open| source.close(open));
            if negative(name) {
                return Reading::Body;
            }
            let arguments = open.map(|open| source.arguments(open)).unwrap_or_default();
            if let (Some(open), Some(first)) = (open, arguments.first()) {
                let inside = open + 1..source.close(open);
                let status = if asserting(name) || (expected && member(name)) {
                    // Its later arguments are a body or a callback.
                    (!source.function(first.clone()))
                        .then(|| only(source, first.clone()))
                        .flatten()
                } else if expected {
                    keyed(source, inside.clone())
                } else {
                    None
                };
                if let Some(status) = status {
                    return Reading::Asserts(status);
                }
                self.callbacks(open);
                body |=
                    name == "then" && inside.into_iter().any(|at| source.word(at) == Some("json"));
            } else if plain(name) == "expectstatus" {
                // `.expectStatus().isEqualTo(422)`
                let end = source.tokens.len().min(at + 6);
                let end = (at + 1..end).find(|&i| source.is(i, ")")).unwrap_or(at + 1);
                if let Some(status) = only(source, at + 1..end) {
                    return Reading::Asserts(status);
                }
            } else if member(name) && !body {
                return Reading::Status(at);
            } else {
                body |= matches!(
                    plain(name).as_str(),
                    "json" | "body" | "data" | "text" | "content" | "headers"
                );
            }
        }
        if body {
            Reading::Body
        } else {
            Reading::Response
        }
    }

    /// A callback on the response gets it: `.then((res) => ...)`, `.end((err, res) => ...)`.
    fn callbacks(&mut self, open: usize) {
        for argument in self.source.arguments(open) {
            let mut start = argument.start;
            while matches!(self.source.word(start), Some("async" | "function")) {
                start += 1;
            }
            let names = if self.source.is(start, "(") {
                if !self
                    .source
                    .function(argument.start..self.source.close(start) + 2)
                {
                    continue;
                }
                self.source
                    .arguments(start)
                    .into_iter()
                    .map(|name| name.start)
                    .collect()
            } else if self.source.is(start + 1, "=>") {
                vec![start]
            } else {
                continue;
            };
            for at in names {
                self.bind(at, Role::Response, argument.end);
            }
        }
    }

    fn name(&mut self, at: usize, role: Role) {
        let Some(&statement) = self.source.statement.get(at) else {
            return;
        };
        self.bind(
            at,
            role,
            self.source.blocks[self.scope(statement)].tokens.end,
        );
    }

    fn bind(&mut self, at: usize, role: Role, until: usize) {
        if let Some(word) = self.source.word(at)
            && !matches!(word, "err" | "error" | "_" | "done")
        {
            self.names.push((word, role, until));
        }
    }

    /// Whether the call at `at` is itself an argument, as in `client.Do(newRequest())`.
    fn passed_on(&mut self, at: usize) -> bool {
        let source = self.source;
        let mut open = source.parent(at);
        // The word that names the method can stand among the arguments of the call.
        while let Some(up) = open.filter(|up| source.close(*up) < source.tokens.len()) {
            let client = source.before(up).map(plain).unwrap_or_default();
            if source.is(up, "(") && !client.starts_with("newrequest") && client != "request" {
                if client == "servehttp" {
                    self.record(up);
                }
                return !client.is_empty();
            }
            open = source.parent(up);
        }
        false
    }

    /// Go writes the response to the recorder that `ServeHTTP` gets.
    fn record(&mut self, open: usize) {
        if let Some(recorder) = self.source.arguments(open).first() {
            self.name(recorder.start, Role::Response);
        }
    }

    /// Where the statement assigns, outside any bracket.
    fn equals(&self, statement: usize) -> Option<usize> {
        let source = self.source;
        let level = source.parent(source.statements[statement].head);
        source
            .own(statement)
            .find(|&at| source.parent(at) == level && (source.is(at, "=") || source.is(at, ":=")))
    }

    /// The names a statement assigns when its value has `role`. A field that is no status has none.
    fn targets(&self, statement: usize, equals: usize, role: Role) -> Vec<(usize, Option<Role>)> {
        let source = self.source;
        let head = source.statements[statement].head;
        let left: Vec<_> = (head..equals)
            .filter(|&at| {
                !matches!(
                    source.word(at),
                    Some("if" | "const" | "let" | "var" | "mut")
                )
            })
            .collect();
        let Some(&first) = left.first() else {
            return Vec::new();
        };
        if source.is(first, "{") {
            return source
                .arguments(first)
                .iter()
                .map(|field| {
                    let renamed = source.is(field.start + 1, ":");
                    let at = field.start + if renamed { 2 } else { 0 };
                    let status = source.word(field.start).is_some_and(member);
                    (at, status.then_some(Role::Status))
                })
                .collect();
        }
        if left.iter().any(|&at| source.is(at, ",")) {
            // Only Go's first return in `resp, err := call()` is unambiguous.
            let first_return = source.language == Language::Go
                && !source.own(statement).any(|at| {
                    at > equals && source.is(at, ",") && source.parent(at) == source.parent(equals)
                });
            return left
                .into_iter()
                .map(|at| (at, (first_return && at == first).then_some(role)))
                .collect();
        }
        // `res: Response` puts its type after the name, `Response res` before it.
        let typed = left.iter().position(|&at| source.is(at, ":"));
        let name = typed.map_or(left.last(), |at| left.get(at.wrapping_sub(1)));
        name.map(|&at| (at, Some(role))).into_iter().collect()
    }

    fn assign(&mut self, statement: usize, role: Role) {
        let source = self.source;
        let own: Vec<_> = source.own(statement).collect();
        if let Some(equals) = self.equals(statement) {
            // A helper holds a function, not its response.
            let helper = own.iter().any(|&at| {
                at > equals
                    && source.parent(at) == source.parent(equals)
                    && source.function(at..at + 1)
            });
            if helper {
                return;
            }
            for (at, role) in self.targets(statement, equals, role) {
                if let Some(role) = role {
                    self.name(at, role);
                }
            }
        }
        // `with client.post('/orders') as response:`
        if source.language == Language::Python
            && let Some(at) = own.iter().rev().find(|&&at| source.word(at) == Some("as"))
        {
            self.name(at + 1, role);
        }
    }

    /// The status the statement asserts for one of the names.
    fn asserted(&mut self, statement: usize) -> Option<u16> {
        let own: Vec<_> = self.source.own(statement).collect();
        own.into_iter().find_map(|at| match self.role(at)? {
            Role::Request => None,
            Role::Status => required(self.source, statement, at),
            Role::Response => match self.follow(at) {
                Reading::Asserts(status) => Some(status),
                Reading::Status(end) => required(self.source, statement, end),
                Reading::Body | Reading::Response => None,
            },
        })
    }

    /// Follows the names through a statement: sent, copied, or given to something else.
    fn rename(&mut self, statement: usize) {
        let source = self.source;
        let own: Vec<_> = source.own(statement).collect();
        for &at in &own {
            if source.word(at).map(plain).as_deref() == Some("servehttp") && source.is(at + 1, "(")
            {
                let arguments = source.arguments(at + 1);
                let ours = arguments
                    .get(1)
                    .is_some_and(|sent| self.role(sent.start) == Some(Role::Request));
                if let Some(recorder) = arguments.first().and_then(|a| source.word(a.start)) {
                    self.names.retain(|(name, _, _)| *name != recorder);
                }
                if ours {
                    self.record(at + 1);
                }
                return;
            }
        }
        let Some(equals) = self.equals(statement) else {
            return;
        };
        let role = own
            .iter()
            .filter(|&&at| at > equals)
            .find_map(|&at| match self.role(at)? {
                Role::Request => Some(Role::Response),
                Role::Status => None,
                Role::Response => match self.follow(at) {
                    Reading::Status(_) => Some(Role::Status),
                    Reading::Response => Some(Role::Response),
                    Reading::Asserts(_) | Reading::Body => None,
                },
            });
        let given: Vec<_> = self
            .targets(statement, equals, Role::Response)
            .into_iter()
            .filter_map(|(at, _)| source.word(at))
            .collect();
        self.names.retain(|(name, _, _)| !given.contains(name));
        if let Some(role) = role {
            self.assign(statement, role);
        }
    }
}
