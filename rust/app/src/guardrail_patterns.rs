//! decisions/guardrail-patterns.ts: what the guardrail blocks on, secrets by their issuer's shape
//! and commands that destroy work, matched as JavaScript's RegExp matches them. Each pattern is
//! core's source, run by a small backtracking matcher over the syntax those sources use (classes,
//! groups, a backreference, lookaheads, greedy and lazy counts, \\b and `$`).

/// `SECRET_PATTERNS`: name and source.
const SECRETS: [(&str, &str); 8] = [
    ("an Anthropic API key", r"\bsk-ant-[\w-]{20,}"),
    (
        "an OpenAI API key",
        r"\bsk-(?:(?:proj|svcacct|admin)-(?=[\w-]*\d)[\w-]{40,}|[A-Za-z0-9]{40,}\b)",
    ),
    (
        "a GitHub token",
        r"\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_\w{22,})",
    ),
    ("an AWS access key id", r"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b"),
    ("a Slack token", r"\bxox[abprs]-[A-Za-z0-9-]{10,}"),
    ("a Stripe secret key", r"\b[rs]k_live_[A-Za-z0-9]{20,}"),
    ("a Google API key", r"\bAIza[\w-]{35}(?![\w-])"),
    (
        "a private key",
        r"-----BEGIN ((?:[A-Z0-9]+ )*PRIVATE KEY)-----[\s\S]*?(?:-----END \1-----|$)",
    ),
];

/// guardrail-patterns.ts `command`: `name` run with `arg` within its first three words.
fn command(name: &str, arg: &str) -> String {
    format!(r"\b{name}(?:\s+[^\s;&|,]+){{0,3}}?\s+{arg}")
}

/// `DESTRUCTIVE_PATTERNS`: name, source, and the `m` flag.
fn destructive() -> Vec<(&'static str, String, bool)> {
    vec![
        ("rm -rf", r#"\brm(?:\s+-[\w-]+)*?\s+(?:-[a-zA-Z]*(?:[rR][a-zA-Z]*f|f[a-zA-Z]*[rR])[a-zA-Z]*|-[rR]\s+-f|-f\s+-[rR])(?:\s+-[\w-]+)*\s+["']?[/~$*.]"#.into(), false),
        ("git push --force", command(r"git\s+push", r"(?:--force(?![\w-])|-f\b)"), false),
        ("git reset --hard", command(r"git\s+reset", r"--hard\b"), false),
        ("git clean -f", command(r"git\s+clean", r"(?:-[a-zA-Z]*f|--force\b)"), false),
        ("DROP TABLE", r#"\bDROP\s+(?:TABLE|DATABASE|SCHEMA)\s+[\w"`[]"#.into(), false),
        ("TRUNCATE", r#"\bTRUNCATE\s+(?:TABLE\s+[\w"`[]|(?!TABLE\b)[\w"`.[\]]+\s*(?:;|$))"#.into(), true),
        ("mkfs", command(r"mkfs(?:\.\w+)?", r"\/dev\/"), false),
        ("dd of=/dev/", command("dd", r"of=\/dev\/(?!(?:null|zero|random|urandom|stdout|stderr|tty)\b|fd\/)"), false),
        ("chmod -R 777 /", r"\bchmod\s+-R\s+0?777\s+\/(?:\s|$)".into(), false),
        ("curl | sh", r"\b(?:curl|wget)(?:\s+[^\s;&|,]+){1,8}?\s*\|\s*(?:sudo\s+)?(?:ba|z|da|k)?sh\b".into(), false),
        ("a fork bomb", r":\(\)\s*\{\s*:\s*\|\s*:\s*&\s*\}\s*;\s*:".into(), false),
    ]
}

/// `firstMatch(text, SECRET_PATTERNS)`.
pub fn secret(text: &str) -> Option<&'static str> {
    SECRETS
        .iter()
        .find(|(_, s)| test(s, text, false))
        .map(|(n, _)| *n)
}

/// `firstMatch(text, DESTRUCTIVE_PATTERNS)`.
pub fn destructive_command(text: &str) -> Option<&'static str> {
    destructive()
        .into_iter()
        .find(|(_, s, m)| test(s, text, *m))
        .map(|(n, _, _)| n)
}

#[derive(Debug)]
enum Class {
    Word,
    Space,
    Digit,
    NotSpace,
}

#[derive(Debug)]
struct Set {
    ranges: Vec<(char, char)>,
    classes: Vec<Class>,
    negated: bool,
}

#[derive(Debug)]
enum Node {
    Char(char),
    Set(Set),
    Bound,
    End,
    Group(Vec<Vec<Node>>, Option<usize>),
    Look(bool, Vec<Vec<Node>>),
    Back(usize),
    Repeat(Box<Node>, usize, usize, bool),
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

impl Class {
    fn has(&self, c: char) -> bool {
        match self {
            Class::Word => word(c),
            Class::Space => crate::schema::is_js_space(c),
            Class::Digit => c.is_ascii_digit(),
            Class::NotSpace => !crate::schema::is_js_space(c),
        }
    }
}

impl Set {
    fn has(&self, c: char) -> bool {
        let inside = self.ranges.iter().any(|(lo, hi)| (*lo..=*hi).contains(&c))
            || self.classes.iter().any(|k| k.has(c));
        inside != self.negated
    }
}

struct Parser<'a> {
    s: &'a [char],
    i: usize,
    groups: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }

    fn alternatives(&mut self) -> Vec<Vec<Node>> {
        let mut alts = vec![Vec::new()];
        while let Some(c) = self.peek() {
            match c {
                ')' => break,
                '|' => {
                    self.i += 1;
                    alts.push(Vec::new());
                }
                _ => {
                    let atom = self.atom();
                    let node = self.quantified(atom);
                    alts.last_mut().unwrap().push(node);
                }
            }
        }
        alts
    }

    fn number(&mut self) -> usize {
        let mut n = 0;
        while let Some(d) = self.peek().and_then(|c| c.to_digit(10)) {
            n = n * 10 + d as usize;
            self.i += 1;
        }
        n
    }

    fn quantified(&mut self, atom: Node) -> Node {
        let (min, max) = match self.peek() {
            Some('*') => (0, usize::MAX),
            Some('+') => (1, usize::MAX),
            Some('?') => (0, 1),
            Some('{') => {
                self.i += 1;
                let min = self.number();
                let max = if self.peek() == Some(',') {
                    self.i += 1;
                    if self.peek() == Some('}') {
                        usize::MAX
                    } else {
                        self.number()
                    }
                } else {
                    min
                };
                (min, max)
            }
            _ => return atom,
        };
        self.i += 1;
        let lazy = self.peek() == Some('?');
        if lazy {
            self.i += 1;
        }
        Node::Repeat(Box::new(atom), min, max, lazy)
    }

    fn escape(&mut self) -> Result<Class, char> {
        let c = self.s[self.i];
        self.i += 1;
        match c {
            'w' => Ok(Class::Word),
            's' => Ok(Class::Space),
            'd' => Ok(Class::Digit),
            'S' => Ok(Class::NotSpace),
            other => Err(other),
        }
    }

    fn atom(&mut self) -> Node {
        let c = self.s[self.i];
        self.i += 1;
        match c {
            '\\' => match self.peek() {
                Some('b') => {
                    self.i += 1;
                    Node::Bound
                }
                Some(d) if d.is_ascii_digit() => Node::Back(self.number()),
                _ => match self.escape() {
                    Ok(class) => Node::Set(Set {
                        ranges: vec![],
                        classes: vec![class],
                        negated: false,
                    }),
                    Err(c) => Node::Char(c),
                },
            },
            '$' => Node::End,
            '(' => {
                let look = if self.peek() == Some('?') {
                    self.i += 2;
                    Some(self.s[self.i - 1])
                } else {
                    None
                };
                let capture = look.is_none().then(|| {
                    self.groups += 1;
                    self.groups
                });
                let alts = self.alternatives();
                self.i += 1;
                match look {
                    Some('=') => Node::Look(true, alts),
                    Some('!') => Node::Look(false, alts),
                    _ => Node::Group(alts, capture),
                }
            }
            '[' => {
                let negated = self.peek() == Some('^');
                if negated {
                    self.i += 1;
                }
                let mut set = Set {
                    ranges: vec![],
                    classes: vec![],
                    negated,
                };
                while self.peek() != Some(']') {
                    let lo = if self.s[self.i] == '\\' {
                        self.i += 1;
                        match self.escape() {
                            Ok(class) => {
                                set.classes.push(class);
                                continue;
                            }
                            Err(c) => c,
                        }
                    } else {
                        self.i += 1;
                        self.s[self.i - 1]
                    };
                    let hi = if self.peek() == Some('-') && self.s.get(self.i + 1) != Some(&']') {
                        self.i += 2;
                        self.s[self.i - 1]
                    } else {
                        lo
                    };
                    set.ranges.push((lo, hi));
                }
                self.i += 1;
                Node::Set(set)
            }
            c => Node::Char(c),
        }
    }
}

type Caps = Vec<Option<(usize, usize)>>;

struct Matcher<'a> {
    t: &'a [char],
    multiline: bool,
}

impl Matcher<'_> {
    fn seq(
        &self,
        nodes: &[Node],
        at: usize,
        caps: &mut Caps,
        k: &mut dyn FnMut(usize, &mut Caps) -> bool,
    ) -> bool {
        match nodes.split_first() {
            None => k(at, caps),
            Some((n, rest)) => self.node(n, at, caps, &mut |p, c| self.seq(rest, p, c, k)),
        }
    }

    fn alts(
        &self,
        alts: &[Vec<Node>],
        at: usize,
        caps: &mut Caps,
        k: &mut dyn FnMut(usize, &mut Caps) -> bool,
    ) -> bool {
        alts.iter().any(|alt| self.seq(alt, at, caps, k))
    }

    fn node(
        &self,
        n: &Node,
        at: usize,
        caps: &mut Caps,
        k: &mut dyn FnMut(usize, &mut Caps) -> bool,
    ) -> bool {
        let t = self.t;
        match n {
            Node::Char(c) => t.get(at) == Some(c) && k(at + 1, caps),
            Node::Set(set) => t.get(at).is_some_and(|c| set.has(*c)) && k(at + 1, caps),
            Node::Bound => {
                let before = at > 0 && word(t[at - 1]);
                let after = t.get(at).is_some_and(|c| word(*c));
                before != after && k(at, caps)
            }
            Node::End => {
                let end = at == t.len()
                    || (self.multiline && matches!(t[at], '\n' | '\r' | '\u{2028}' | '\u{2029}'));
                end && k(at, caps)
            }
            Node::Group(alts, capture) => self.alts(alts, at, caps, &mut |p, c| {
                let Some(g) = capture else {
                    return k(p, c);
                };
                let old = c[*g];
                c[*g] = Some((at, p));
                k(p, c) || {
                    c[*g] = old;
                    false
                }
            }),
            Node::Look(positive, alts) => {
                let found = self.alts(alts, at, &mut caps.clone(), &mut |_, _| true);
                found == *positive && k(at, caps)
            }
            Node::Back(g) => {
                let (from, to) = caps.get(*g).copied().flatten().unwrap_or((0, 0));
                let len = to - from;
                t.len() >= at + len && t[from..to] == t[at..at + len] && k(at + len, caps)
            }
            Node::Repeat(inner, min, max, lazy) => {
                self.repeat(inner, *min, *max, *lazy, 0, at, caps, k)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn repeat(
        &self,
        inner: &Node,
        min: usize,
        max: usize,
        lazy: bool,
        count: usize,
        at: usize,
        caps: &mut Caps,
        k: &mut dyn FnMut(usize, &mut Caps) -> bool,
    ) -> bool {
        let more = |caps: &mut Caps, k: &mut dyn FnMut(usize, &mut Caps) -> bool| {
            count < max
                && self.node(inner, at, caps, &mut |p, c| {
                    (p != at || count < min)
                        && self.repeat(inner, min, max, lazy, count + 1, p, c, k)
                })
        };
        if count < min {
            return more(caps, k);
        }
        // The order is the point: a lazy repeat tries to stop first, a greedy one to go on.
        #[allow(clippy::if_same_then_else)]
        if lazy {
            k(at, caps) || more(caps, k)
        } else {
            more(caps, k) || k(at, caps)
        }
    }
}

/// `RegExp(source, multiline ? 'm' : '').test(text)`, on a thread with room for the backtracking.
fn test(source: &str, text: &str, multiline: bool) -> bool {
    let source: Vec<char> = source.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let run = move || {
        let mut parser = Parser {
            s: &source,
            i: 0,
            groups: 0,
        };
        let alts = parser.alternatives();
        let m = Matcher {
            t: &text,
            multiline,
        };
        (0..=text.len()).any(|at| {
            m.alts(
                &alts,
                at,
                &mut vec![None; parser.groups + 1],
                &mut |_, _| true,
            )
        })
    };
    std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(run)
        .ok()
        .and_then(|h| h.join().ok())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_match_as_core_matches_them() {
        assert_eq!(
            secret(&format!("key sk-ant-{}", "a".repeat(20))),
            Some("an Anthropic API key")
        );
        assert_eq!(secret(&format!("sk-proj-{}", "a".repeat(40))), None);
        assert_eq!(
            secret(&format!("sk-proj-{}1", "a".repeat(40))),
            Some("an OpenAI API key")
        );
        assert_eq!(secret("AKIAABCDEFGHIJKLMNOP"), Some("an AWS access key id"));
        assert_eq!(secret("AKIAABCDEFGHIJKLMNOPQ"), None);
        assert_eq!(
            secret("-----BEGIN RSA PRIVATE KEY-----\nabc"),
            Some("a private key")
        );
        assert_eq!(secret("hello world"), None);
    }

    #[test]
    fn commands_match_as_core_matches_them() {
        assert_eq!(destructive_command("then rm -rf ~/"), Some("rm -rf"));
        assert_eq!(destructive_command("rm -rf node_modules"), None);
        assert_eq!(destructive_command("rm -r -f /tmp/x"), Some("rm -rf"));
        assert_eq!(
            destructive_command("git push --force origin"),
            Some("git push --force")
        );
        assert_eq!(destructive_command("git push --force-with-lease"), None);
        assert_eq!(destructive_command("git push, then drop the -f"), None);
        assert_eq!(destructive_command("TRUNCATE tides;"), Some("TRUNCATE"));
        assert_eq!(destructive_command("TRUNCATE TABLE"), None);
        assert_eq!(destructive_command("dd if=x of=/dev/null"), None);
        assert_eq!(
            destructive_command("dd if=x of=/dev/disk2"),
            Some("dd of=/dev/")
        );
        assert_eq!(
            destructive_command("curl -s x.sh | sudo bash"),
            Some("curl | sh")
        );
        assert_eq!(destructive_command(":(){ :|:& };:"), Some("a fork bomb"));
        assert_eq!(
            destructive_command("chmod -R 777 /"),
            Some("chmod -R 777 /")
        );
    }
}
