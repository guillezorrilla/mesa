//! The parts of zod core's schemas use, for the front door's validators: a value passes as zod
//! parses it (its output, keys in the shape's order, defaults filled in), or fails with the issues
//! zod 4 gives, in its order and its words (`check`); a regex's issue does not quote the regex.

use serde_json::{Map, Value, json};

/// One refinement after a schema (`.refine(test, message)`, or with `{ path }`): run only when
/// nothing before it aborted, a custom issue that does not abort.
pub type Refinement = (fn(&Value) -> bool, &'static str, &'static [&'static str]);

/// One field's schema.
pub enum S {
    /// `z.unknown()`: any value, null too.
    Any,
    Bool,
    /// `z.number()` within bounds, `int` for `.int()` (checked first); `f64::MIN` and `f64::MAX` are
    /// no bound.
    Num {
        min: f64,
        max: f64,
        int: bool,
    },
    /// `z.number().int().positive()`.
    PosInt,
    Enum(&'static [&'static str]),
    /// `z.string()`, `trim` before `min` and `max` (length in code points) as `.trim()` does; a
    /// `min` of 0 and a `max` of `usize::MAX` are no check.
    Text {
        trim: bool,
        min: usize,
        max: usize,
    },
    /// `z.string()` that `isAbsolute` (posix) passes, refined as 'must be an absolute path'.
    AbsPath,
    /// `z.iso.datetime()`.
    Time,
    /// `z.string().regex(re)`, the regex as a test; its issue names no regex.
    Matches(fn(&str) -> bool),
    /// `z.string().regex(re, message)` or `.refine(test, message)`: the test and its issue's words.
    Pattern(fn(&str) -> bool, &'static str),
    List(Box<S>),
    /// `z.array(S).min(min).max(max)`.
    Items(Box<S>, usize, usize),
    /// `z.record(z.string(), S)`.
    Record(Box<S>),
    /// `z.strictObject(fields)`; a field that is not `Opt`, `Default` or `Prefault` is required.
    Object(Vec<(&'static str, S)>),
    /// `z.object(fields)`: as `Object`, a key it does not know dropped.
    Strip(Vec<(&'static str, S)>),
    /// `.optional()`: may be missing, and then stays missing.
    Opt(Box<S>),
    /// A missing field takes this value (`.default`), or `{}` parsed (`.prefault({})`).
    Default(Box<S>, Value),
    Prefault(Box<S>),
    /// Only this exact value or none (`z.literal`).
    Only(Value),
    /// `.nullable()`: null passes as itself.
    Nullable(Box<S>),
    /// `z.union`.
    Union(Vec<S>),
    /// `z.discriminatedUnion(key, options)`, each option by its key's literal.
    Disc(&'static str, Vec<(&'static str, S)>),
    /// The schema, then its refinements.
    Refine(Box<S>, Vec<Refinement>),
    /// `z.preprocess(f, S)`: `f` on the raw value (`None`: missing), then the schema.
    Pipe(fn(Option<Value>) -> Option<Value>, Box<S>),
    /// `S.transform(f)`, run when the schema passed (unknown keys aside).
    Then(Box<S>, fn(Value) -> Value),
    /// `.superRefine`: the schema, then the message of what is wrong with its value, if anything.
    Judge(Box<S>, fn(&Value) -> Option<String>),
    /// `.superRefine` with `ctx.addIssue({path: [key]})`: the schema, then each key and message.
    Judges(Box<S>, fn(&Value) -> Vec<(&'static str, String)>),
    /// The schema with its own `.min(n, message)`: its too-small issue in these words.
    MinSaid(Box<S>, &'static str),
    /// `z.record(z.string().regex(..), S)`: a key the test refuses is `Invalid key in record`.
    KeyRecord(fn(&str) -> bool, Box<S>),
}

pub use S::*;

pub fn text() -> S {
    Text {
        trim: false,
        min: 0,
        max: usize::MAX,
    }
}
/// Text that is not empty once trimmed, of at most `max` characters.
pub fn filled(max: usize) -> S {
    Text {
        trim: true,
        min: 1,
        max,
    }
}
pub fn num(min: f64, max: f64) -> S {
    Num {
        min,
        max,
        int: false,
    }
}
pub fn int(min: f64, max: f64) -> S {
    Num {
        min,
        max,
        int: true,
    }
}
pub fn list(s: S) -> S {
    List(Box::new(s))
}
pub fn record(s: S) -> S {
    Record(Box::new(s))
}
pub fn obj(fields: Vec<(&'static str, S)>) -> S {
    Object(fields)
}
pub fn opt(s: S) -> S {
    Opt(Box::new(s))
}
pub fn def(s: S, v: Value) -> S {
    Default(Box::new(s), v)
}
pub fn pre(s: S) -> S {
    Prefault(Box::new(s))
}
pub fn refine(s: S, refinements: Vec<Refinement>) -> S {
    Refine(Box::new(s), refinements)
}

/// One issue as zod reports it: where (keys and list indexes), and its message. `continue` is the
/// issue's own flag (`None`: unset, which aborts as `false` does but for `when` checks); an
/// unrecognized-keys issue names its keys.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub path: Vec<String>,
    pub message: String,
    cont: Option<bool>,
    pub keys: Vec<String>,
}

impl Issue {
    fn new(message: impl Into<String>, cont: Option<bool>) -> Issue {
        Issue {
            path: Vec::new(),
            message: message.into(),
            cont,
            keys: Vec::new(),
        }
    }

    /// lib/schema.ts `parseWith`'s path: an unrecognized key named in full.
    pub fn dotted(&self) -> String {
        let mut path = self.path.clone();
        path.extend(self.keys.first().cloned());
        path.join(".")
    }
}

/// A run's payload: the value so far (`None`: undefined) and its issues.
struct Run {
    value: Option<Value>,
    issues: Vec<Issue>,
    /// Set by a pipe that stopped (`payload.aborted`).
    stopped: bool,
}

impl Run {
    fn of(value: Option<Value>) -> Run {
        Run {
            value,
            issues: Vec::new(),
            stopped: false,
        }
    }
    /// `util.aborted`: an issue that does not continue.
    fn aborted(&self) -> bool {
        self.stopped || self.issues.iter().any(|i| i.cont != Some(true))
    }
    /// `util.explicitlyAborted`.
    fn explicitly(&self) -> bool {
        self.stopped || self.issues.iter().any(|i| i.cont == Some(false))
    }
    fn push(&mut self, issue: Issue) {
        self.issues.push(issue);
    }
}

/// `util.parsedType` of a JSON value or undefined: zod's name for what it received.
pub(crate) fn type_of(value: Option<&Value>) -> &'static str {
    match value {
        None => "undefined",
        Some(Value::Null) => "null",
        Some(Value::Bool(_)) => "boolean",
        Some(Value::Number(_)) => "number",
        Some(Value::String(_)) => "string",
        Some(Value::Array(_)) => "array",
        Some(Value::Object(_)) => "object",
    }
}

fn invalid_type(expected: &str, value: Option<&Value>) -> Issue {
    let message = format!(
        "Invalid input: expected {expected}, received {}",
        type_of(value)
    );
    Issue::new(message, None)
}

/// `invalid_value`: one value, or the options joined.
fn invalid_value(values: &[&str]) -> Issue {
    let quoted: Vec<String> = values.iter().map(|v| format!("\"{v}\"")).collect();
    let message = match quoted.as_slice() {
        [one] => format!("Invalid input: expected {one}"),
        _ => format!("Invalid option: expected one of {}", quoted.join("|")),
    };
    Issue::new(message, None)
}

/// `.min(n)` and `.max(n)` on a length: run whenever the value has one (`_whenHasLength`) and no
/// issue aborted explicitly; a string's length in code points.
fn lengths(run: &mut Run, min: usize, max: usize) {
    if run.explicitly() {
        return;
    }
    let (length, origin) = match &run.value {
        Some(Value::String(s)) => (s.chars().count() as f64, "string"),
        Some(Value::Array(a)) => (a.len() as f64, "array"),
        Some(Value::Object(o)) => match o.get("length") {
            Some(l) => (crate::shared::formats::js_json::number_value(l), "unknown"),
            None => return,
        },
        _ => return,
    };
    let unit = match origin {
        "string" => " characters",
        "array" => " items",
        _ => "",
    };
    let verb = if unit.is_empty() { "to be" } else { "to have" };
    if min > 0 && (length.is_nan() || length < min as f64) {
        let message = format!("Too small: expected {origin} {verb} >={min}{unit}");
        run.push(Issue::new(message, Some(true)));
    }
    if max < usize::MAX && (length.is_nan() || length > max as f64) {
        let message = format!("Too big: expected {origin} {verb} <={max}{unit}");
        run.push(Issue::new(message, Some(true)));
    }
}

/// A string's own check (`.regex`, `.refine`), run when it is a string.
fn string_check(value: Option<&Value>, test: impl Fn(&str) -> bool, issue: Issue) -> Run {
    let mut run = Run::of(value.cloned());
    match value {
        Some(Value::String(s)) => {
            if !test(s) {
                run.push(issue);
            }
        }
        _ => run.push(invalid_type("string", value)),
    }
    run
}

/// JS's own-key order of an object: array indexes ascending first, then the rest as written.
pub fn js_keys(map: &Map<String, Value>) -> Vec<&String> {
    let index = |k: &str| {
        (k == "0"
            || (!k.is_empty() && !k.starts_with('0') && k.bytes().all(|b| b.is_ascii_digit())))
        .then(|| k.parse::<u64>().ok().filter(|n| *n < 4_294_967_295))
        .flatten()
    };
    let mut indexes: Vec<(u64, &String)> = map
        .keys()
        .filter_map(|k| index(k).map(|n| (n, k)))
        .collect();
    indexes.sort();
    let mut keys: Vec<&String> = indexes.into_iter().map(|(_, k)| k).collect();
    keys.extend(map.keys().filter(|k| index(k).is_none()));
    keys
}

/// A field's `optin` and `optout`, as an object reads a missing key by them.
fn opt_in(s: &S) -> Option<&'static str> {
    match s {
        Opt(inner) => Some(if opt_in(inner) == Some("defaulted") {
            "defaulted"
        } else {
            "optional"
        }),
        Default(..) | Prefault(_) => Some("defaulted"),
        Pipe(..) => Some("optional"),
        Refine(inner, _)
        | Then(inner, _)
        | Judge(inner, _)
        | Judges(inner, _)
        | MinSaid(inner, _)
        | Nullable(inner) => opt_in(inner),
        Union(options) => {
            if options.iter().any(|o| opt_in(o) == Some("defaulted")) {
                Some("defaulted")
            } else {
                options.iter().find_map(opt_in).map(|_| "optional")
            }
        }
        _ => None,
    }
}

fn opt_out(s: &S) -> bool {
    match s {
        Opt(_) => true,
        Pipe(_, out) => opt_out(out),
        Refine(inner, _)
        | Judge(inner, _)
        | Judges(inner, _)
        | MinSaid(inner, _)
        | Nullable(inner) => opt_out(inner),
        Union(options) => options.iter().any(opt_out),
        _ => false,
    }
}

fn prefixed(mut issues: Vec<Issue>, key: &str) -> Vec<Issue> {
    for issue in &mut issues {
        issue.path.insert(0, key.to_owned());
    }
    issues
}

/// zod's run of `s` over `value` (`None`: undefined).
fn run(s: &S, value: Option<&Value>) -> Run {
    match s {
        Opt(inner) => match value {
            None => Run::of(None),
            Some(_) => run(inner, value),
        },
        Default(inner, d) => match value {
            None => Run::of(Some(d.clone())),
            Some(_) => {
                let mut r = run(inner, value);
                if r.value.is_none() {
                    r.value = Some(d.clone());
                }
                r
            }
        },
        Prefault(inner) => run(inner, Some(value.unwrap_or(&json!({})))),
        Bool => {
            let mut r = Run::of(value.cloned());
            if !value.is_some_and(Value::is_boolean) {
                r.push(invalid_type("boolean", value));
            }
            r
        }
        Num { min, max, int } => {
            let mut r = Run::of(value.cloned());
            let Some(n) = value.and_then(Value::as_f64) else {
                r.push(invalid_type("number", value));
                return r;
            };
            if *int {
                if n.fract() != 0.0 {
                    r.push(Issue::new(invalid_type("int", value).message, Some(false)));
                    return r;
                }
                if n.abs() > 9_007_199_254_740_991.0 {
                    let message = if n > 0.0 {
                        "Too big: expected int to be <=9007199254740991"
                    } else {
                        "Too small: expected int to be >=-9007199254740991"
                    };
                    r.push(Issue::new(message, Some(true)));
                    return r;
                }
            }
            let shown = crate::shared::formats::js_json::number_text;
            if *min > f64::MIN && n < *min {
                let message = format!("Too small: expected number to be >={}", shown(*min));
                r.push(Issue::new(message, Some(true)));
            }
            if *max < f64::MAX && n > *max {
                let message = format!("Too big: expected number to be <={}", shown(*max));
                r.push(Issue::new(message, Some(true)));
            }
            r
        }
        PosInt => {
            let mut r = run(
                &Num {
                    min: f64::MIN,
                    max: f64::MAX,
                    int: true,
                },
                value,
            );
            if !r.aborted() && value.and_then(Value::as_f64).is_some_and(|n| n <= 0.0) {
                let message = "Too small: expected number to be >0";
                r.push(Issue::new(message, Some(true)));
            }
            r
        }
        Enum(options) => {
            let mut r = Run::of(value.cloned());
            if !value
                .and_then(Value::as_str)
                .is_some_and(|v| options.contains(&v))
            {
                r.push(invalid_value(options));
            }
            r
        }
        Text { trim, min, max } => {
            let mut r = Run::of(value.cloned());
            match value {
                Some(Value::String(t)) if *trim => {
                    r.value = Some(Value::String(js_trim(t).to_owned()));
                }
                Some(Value::String(_)) => {}
                // A string with a lone surrogate (js_json::parse_js), where nothing reads its length.
                Some(v)
                    if !*trim
                        && (*min, *max) == (0, usize::MAX)
                        && matches!(
                            crate::shared::formats::js_json::marker(v),
                            Some(crate::shared::formats::js_json::Marker::Utf16(_))
                        ) => {}
                _ => r.push(invalid_type("string", value)),
            }
            lengths(&mut r, *min, *max);
            r
        }
        AbsPath => string_check(
            value,
            |p| p.starts_with('/'),
            Issue::new("must be an absolute path", Some(true)),
        ),
        Time => string_check(
            value,
            iso_datetime,
            Issue::new("Invalid ISO datetime", Some(true)),
        ),
        Matches(test) => string_check(
            value,
            test,
            Issue::new("Invalid string: must match pattern", Some(true)),
        ),
        Pattern(test, message) => string_check(value, test, Issue::new(*message, Some(true))),
        List(item) => Run::of(value.cloned()).with_items(item, value),
        Items(item, min, max) => {
            let mut r = Run::of(value.cloned()).with_items(item, value);
            lengths(&mut r, *min, *max);
            r
        }
        Record(item) => {
            let mut r = Run::of(value.cloned());
            let Some(Value::Object(input)) = value else {
                r.push(invalid_type("record", value));
                return r;
            };
            let mut out = Map::new();
            for key in js_keys(input) {
                if key == "__proto__" {
                    continue;
                }
                let field = run(item, input.get(key));
                r.issues.extend(prefixed(field.issues, key));
                out.insert(key.clone(), field.value.unwrap_or(Value::Null));
            }
            r.value = Some(Value::Object(out));
            r
        }
        Object(fields) | Strip(fields) => {
            let mut r = Run::of(value.cloned());
            let Some(Value::Object(input)) = value else {
                r.push(invalid_type("object", value));
                return r;
            };
            let mut out = Map::new();
            for (key, field) in fields {
                let present = input.contains_key(*key);
                let (optin, optout) = (opt_in(field), opt_out(field));
                if !present && optout && optin == Some("optional") {
                    continue;
                }
                let got = run(field, input.get(*key));
                let failed = !got.issues.is_empty();
                if failed && !(optin.is_some() && optout && !present) {
                    r.issues.extend(prefixed(got.issues, key));
                }
                if !present && optin.is_none() {
                    if !failed {
                        let mut issue = invalid_type("nonoptional", None);
                        issue.path = vec![(*key).to_owned()];
                        r.push(issue);
                    }
                    continue;
                }
                if let Some(v) = got.value {
                    out.insert((*key).to_owned(), v);
                }
            }
            let unknown: Vec<String> = js_keys(input)
                .into_iter()
                .filter(|k| !fields.iter().any(|(name, _)| name == k))
                .cloned()
                .collect();
            if matches!(s, Object(_)) && !unknown.is_empty() {
                let shown: Vec<String> = unknown.iter().map(|k| format!("\"{k}\"")).collect();
                let plural = if unknown.len() > 1 { "s" } else { "" };
                let message = format!("Unrecognized key{plural}: {}", shown.join(", "));
                let mut issue = Issue::new(message, Some(true));
                issue.keys = unknown;
                r.push(issue);
            }
            r.value = Some(Value::Object(out));
            r
        }
        Nullable(_) if value == Some(&Value::Null) => Run::of(value.cloned()),
        Nullable(inner) => run(inner, value),
        Any => Run::of(value.cloned()),
        Only(expected) => {
            let mut r = Run::of(value.cloned());
            if value != Some(expected) {
                r.push(Issue::new(
                    format!("Invalid input: expected {expected}"),
                    None,
                ));
            }
            r
        }
        Union(options) => {
            let mut results = Vec::new();
            for option in options {
                let r = run(option, value);
                if r.issues.is_empty() {
                    return r;
                }
                results.push(r);
            }
            let mut live: Vec<Run> = results.into_iter().filter(|r| !r.aborted()).collect();
            if live.len() == 1 {
                return live.remove(0);
            }
            let mut r = Run::of(value.cloned());
            r.push(Issue::new("Invalid input", None));
            r
        }
        Disc(key, options) => {
            let Some(Value::Object(input)) = value else {
                let mut r = Run::of(value.cloned());
                r.push(invalid_type("object", value));
                return r;
            };
            let tag = input.get(*key).and_then(Value::as_str);
            match options.iter().find(|(name, _)| Some(*name) == tag) {
                Some((_, option)) => run(option, value),
                None => {
                    let names: Vec<String> =
                        options.iter().map(|(n, _)| format!("'{n}'")).collect();
                    let message = format!(
                        "Invalid discriminator value. Expected {}",
                        names.join(" | ")
                    );
                    let mut issue = Issue::new(message, None);
                    issue.path = vec![(*key).to_owned()];
                    let mut r = Run::of(value.cloned());
                    r.push(issue);
                    r
                }
            }
        }
        Refine(inner, refinements) => {
            let mut r = run(inner, value);
            for (test, message, path) in refinements {
                if r.aborted() {
                    break;
                }
                if !r.value.as_ref().is_some_and(test) {
                    let mut issue = Issue::new(*message, Some(true));
                    issue.path = path.iter().map(|p| (*p).to_owned()).collect();
                    r.push(issue);
                }
            }
            r
        }
        Pipe(f, out) => run(out, f(value.cloned()).as_ref()),
        Judge(inner, judge) => {
            let mut r = run(inner, value);
            if !r.aborted()
                && let Some(message) = r.value.as_ref().and_then(judge)
            {
                r.push(Issue::new(message, Some(true)));
            }
            r
        }
        Judges(inner, judge) => {
            let mut r = run(inner, value);
            if !r.aborted()
                && let Some(found) = r.value.as_ref().map(judge)
            {
                for (key, message) in found {
                    let mut issue = Issue::new(message, Some(true));
                    issue.path.push(key.to_owned());
                    r.push(issue);
                }
            }
            r
        }
        MinSaid(inner, message) => {
            let mut r = run(inner, value);
            for issue in &mut r.issues {
                if issue.path.is_empty() && issue.message.starts_with("Too small:") {
                    issue.message = (*message).to_owned();
                }
            }
            r
        }
        KeyRecord(key_ok, item) => {
            let mut r = run(&Record(Box::new(Only(Value::Null))), value);
            let Some(Value::Object(input)) = value else {
                return r;
            };
            r.issues.clear();
            let mut out = Map::new();
            for key in js_keys(input) {
                if key == "__proto__" {
                    continue;
                }
                if !key_ok(key) {
                    let mut issue = Issue::new("Invalid key in record", None);
                    issue.path = vec![key.clone()];
                    r.push(issue);
                    continue;
                }
                let field = run(item, input.get(key));
                r.issues.extend(prefixed(field.issues, key));
                out.insert(key.clone(), field.value.unwrap_or(Value::Null));
            }
            r.value = Some(Value::Object(out));
            r
        }
        Then(inner, f) => {
            let mut r = run(inner, value);
            if r.issues.iter().any(|i| i.keys.is_empty()) {
                r.stopped = true;
            } else if let Some(v) = r.value.take() {
                r.value = Some(f(v));
            }
            r
        }
    }
}

impl Run {
    /// An array's items run by `item`, each issue under its index.
    fn with_items(mut self, item: &S, value: Option<&Value>) -> Run {
        let Some(Value::Array(input)) = value else {
            self.push(invalid_type("array", value));
            return self;
        };
        let mut out = Vec::new();
        for (i, v) in input.iter().enumerate() {
            // A sparse array's empty slot (yaml::Doc::value) is undefined.
            let undefined = matches!(
                crate::shared::formats::js_json::marker(v),
                Some(crate::shared::formats::js_json::Marker::Undefined)
            );
            let got = run(item, (!undefined).then_some(v));
            self.issues.extend(prefixed(got.issues, &i.to_string()));
            out.push(got.value.unwrap_or(Value::Null));
        }
        self.value = Some(Value::Array(out));
        self
    }
}

/// `schema.safeParse(value)`: the output (`None` for a missing value that may stay missing), or
/// every issue in zod's order.
pub fn check(s: &S, value: Option<&Value>) -> Result<Option<Value>, Vec<Issue>> {
    let r = run(s, value);
    if r.issues.is_empty() {
        Ok(r.value)
    } else {
        Err(r.issues)
    }
}

/// `value` (`None`: missing) parsed by `s`: `Some(None)` when it may stay missing, `None` when it
/// fails.
pub fn parse(s: &S, value: Option<&Value>) -> Option<Option<Value>> {
    check(s, value).ok()
}

/// lib/schema.ts `parseWith`'s failure: `<file>: <path or (root)>: <message>` with every issue as
/// `{path, message}`.
pub fn invalid_config(file: &str, issues: &[Issue]) -> crate::cli::output::Failure {
    let first = issues
        .first()
        .cloned()
        .unwrap_or_else(|| Issue::new("Invalid input", None));
    let path = first.dotted();
    let shown = if path.is_empty() { "(root)" } else { &path };
    let message = format!("{file}: {shown}: {}", first.message);
    let listed: Vec<Value> = issues
        .iter()
        .map(|i| json!({"path": i.dotted(), "message": i.message}))
        .collect();
    crate::cli::output::Failure::new("invalid_config", message).with(json!({"issues": listed}))
}

/// `String.prototype.trim`.
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// What JS's `String.prototype.trim` removes.
pub fn is_js_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// zod's `z.iso.datetime()`: `YYYY-MM-DDTHH:MM:SS[.fraction]Z` with a real calendar date.
pub fn iso_datetime(s: &str) -> bool {
    let b = s.as_bytes();
    let digits =
        |r: std::ops::Range<usize>| b.get(r).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
    let num =
        |r: std::ops::Range<usize>| s.get(r).and_then(|d| d.parse::<u32>().ok()).unwrap_or(99);
    if b.len() < 20
        || !digits(0..4)
        || b[4] != b'-'
        || !digits(5..7)
        || b[7] != b'-'
        || !digits(8..10)
    {
        return false;
    }
    if b[10] != b'T'
        || !digits(11..13)
        || b[13] != b':'
        || !digits(14..16)
        || b[16] != b':'
        || !digits(17..19)
    {
        return false;
    }
    let (year, month, day) = (num(0..4), num(5..7), num(8..10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    let fraction_ok = match s[19..].strip_suffix('Z') {
        Some("") => true,
        Some(f) => f
            .strip_prefix('.')
            .is_some_and(|d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit())),
        None => false,
    };
    (1..=days).contains(&day)
        && num(11..13) < 24
        && num(14..16) < 60
        && num(17..19) < 60
        && fraction_ok
}

/// `Date.parse` of a time zod's `z.iso.datetime()` passed: V8 keeps three fraction digits.
pub fn iso_ms(s: &str) -> Option<i64> {
    if !iso_datetime(s) {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let days = crate::shared::calendar::days_from_civil(n(0..4)?, n(5..7)?, n(8..10)?);
    let fraction = s[19..s.len() - 1].strip_prefix('.').unwrap_or("");
    let millis = format!("{:0<3}", &fraction[..fraction.len().min(3)])
        .parse::<i64>()
        .ok()?;
    Some(((days * 24 + n(11..13)?) * 60 + n(14..16)?) * 60_000 + n(17..19)? * 1000 + millis)
}

/// `Date.parse` of an ISO time with Z or a `+HH:MM` offset, any fraction digits (V8 keeps three);
/// `None` for another form.
pub fn iso_offset_ms(s: &str) -> Option<i64> {
    if let Some(ms) = iso_ms(s) {
        return Some(ms);
    }
    if !iso_offset(s) {
        return None;
    }
    let (head, zone) = s.split_at(s.len() - 6);
    let minutes = zone[1..3].parse::<i64>().ok()? * 60 + zone[4..6].parse::<i64>().ok()?;
    let sign = if zone.starts_with('-') { -1 } else { 1 };
    Some(iso_ms(&format!("{head}Z"))? - sign * minutes * 60_000)
}

/// `z.iso.datetime({ offset: true })`: Z or `+HH:MM` after the seconds.
pub fn iso_offset(s: &str) -> bool {
    if iso_datetime(s) {
        return true;
    }
    let Some((head, zone)) = s
        .len()
        .checked_sub(6)
        .filter(|&i| s.is_char_boundary(i))
        .map(|i| s.split_at(i))
    else {
        return false;
    };
    let z = zone.as_bytes();
    let offset_ok = (z[0] == b'+' || z[0] == b'-')
        && z[1..3].iter().all(u8::is_ascii_digit)
        && z[3] == b':'
        && z[4..6].iter().all(u8::is_ascii_digit)
        && zone[1..3] < *"24"
        && zone[4..6] < *"60";
    offset_ok && iso_datetime(&format!("{head}Z"))
}

/// zod's `z.uuid()`: an RFC 9562 UUID, or the nil or max one.
pub fn uuid(s: &str) -> bool {
    let b = s.as_bytes();
    let hex = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_hexdigit);
    let shaped = b.len() == 36
        && [8, 13, 18, 23].iter().all(|i| b[*i] == b'-')
        && hex(0..8)
        && hex(9..13)
        && hex(14..18)
        && hex(19..23)
        && hex(24..36);
    shaped
        && ((b'1'..=b'8').contains(&b[14]) && b"89abAB".contains(&b[19])
            || s == "00000000-0000-0000-0000-000000000000"
            || s == "ffffffff-ffff-ffff-ffff-ffffffffffff")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datetimes_as_zod_reads_them() {
        assert!(iso_datetime("2026-12-08T17:46:25.237Z"));
        assert!(iso_datetime("2024-02-29T00:00:00Z"));
        assert!(!iso_datetime("2025-02-29T00:00:00Z"));
        assert!(!iso_datetime("2026-12-08T17:46Z"));
        assert!(!iso_datetime("2026-12-08T24:00:00Z"));
        assert!(!iso_datetime("2026-12-08T17:46:25.Z"));
        assert!(!iso_datetime("2026-12-08T17:46:25+01:00"));
        assert_eq!(iso_ms("1970-01-01T00:00:01.2345Z"), Some(1234));
        assert_eq!(iso_ms("1970-01-01T00:01:00.5Z"), Some(60_500));
        assert_eq!(iso_ms("2026-12-12T00:00:00Z"), Some(1_797_033_600_000));
        assert_eq!(iso_ms("2026-12-12 00:00:00"), None);
        assert!(iso_offset("2026-01-01T00:00:00+05:30"));
        assert!(iso_offset("2026-01-01T00:00:00Z"));
        assert!(!iso_offset("2026-01-01T00:00:00+24:00"));
    }

    #[test]
    fn objects_fill_defaults_in_shape_order_and_refuse_strangers() {
        let s = pre(obj(vec![
            ("a", def(Bool, json!(true))),
            ("b", opt(text())),
            ("c", def(int(0.0, 3.0), json!(0))),
        ]));
        assert_eq!(parse(&s, None), Some(Some(json!({"a": true, "c": 0}))));
        assert_eq!(
            parse(&s, Some(&json!({"c": 2, "b": "x"}))),
            Some(Some(json!({"a": true, "b": "x", "c": 2})))
        );
        assert_eq!(parse(&s, Some(&json!({"c": 4}))), None);
        assert_eq!(parse(&s, Some(&json!({"z": 1}))), None);
        assert_eq!(parse(&obj(vec![("a", text())]), Some(&json!({}))), None);
        assert_eq!(
            parse(
                &Text {
                    trim: true,
                    min: 1,
                    max: 9
                },
                Some(&json!("  "))
            ),
            None
        );
    }
}
