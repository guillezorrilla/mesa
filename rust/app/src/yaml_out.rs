//! YAML as core writes it: the `yaml` package's (2.9.1) `stringify` with its default options,
//! for JSON values (lib/yaml-file.ts `writeYaml`, vault notes' frontmatter). Block maps and lists,
//! empty ones as `{}` and `[]`, strings plain where they read back as text, else quoted or a block
//! scalar, lines folded at 80 columns, a character past U+FFFF counted as JS counts it (two). A
//! key over 1024 characters or a number JS writes with an exponent is `None`, for the original.

use serde_json::Value;

const WIDTH: i64 = 80;
const MIN_CONTENT: i64 = 20;
const STEP: &str = "  ";

/// A scalar's style, as the `yaml` package keeps it on a node it read (Scalar.type).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    Plain,
    Single,
    Double,
    Folded,
    Literal,
}

/// `stringify(value)`, with `header` as the document's comment before it (writeYaml).
pub fn document(value: &Value, header: Option<&str>) -> Option<String> {
    document_with(value, header, &Vec::new())
}

/// `document`, each scalar at a path of `styles` in its style, as a node read with that style is
/// written.
pub fn document_with(
    value: &Value,
    header: Option<&str>,
    styles: &crate::yaml::Styles,
) -> Option<String> {
    let mut w = Writer {
        styles,
        path: Vec::new(),
    };
    let body = w.node(value, &Ctx::root())?;
    let head = header
        .map(|h| format!("{}\n\n", comment(&format!(" {h}"))))
        .unwrap_or_default();
    Some(format!("{head}{body}\n"))
}

/// stringifyComment: each line but an empty one prefixed with `#`.
fn comment(text: &str) -> String {
    text.split('\n')
        .map(|line| match line {
            "" => String::new(),
            " " => "#".into(),
            _ => format!("#{line}"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Clone)]
struct Ctx {
    indent: String,
    implicit_key: bool,
    indent_at_start: Option<i64>,
}

impl Ctx {
    fn root() -> Ctx {
        Ctx {
            indent: String::new(),
            implicit_key: false,
            indent_at_start: None,
        }
    }

    /// A pair's context in a map written at `self`: one step in.
    fn pair(&self) -> Ctx {
        Ctx {
            indent: format!("{}{STEP}", self.indent),
            implicit_key: false,
            indent_at_start: self.indent_at_start,
        }
    }
}

fn units(s: &str) -> i64 {
    s.encode_utf16().count() as i64
}

struct Writer<'a> {
    styles: &'a crate::yaml::Styles,
    path: Vec<String>,
}

impl Writer<'_> {
    fn node(&mut self, value: &Value, ctx: &Ctx) -> Option<String> {
        match value {
            Value::Object(map) => {
                if map.is_empty() {
                    return Some("{}".into());
                }
                let mut lines = Vec::new();
                for (key, v) in map {
                    self.path.push(key.clone());
                    let line = self.pair(key, v, ctx);
                    self.path.pop();
                    lines.push(line?);
                }
                Some(lines.join(&format!("\n{}", ctx.indent)))
            }
            Value::Array(items) => {
                if items.is_empty() {
                    return Some("[]".into());
                }
                let item = Ctx {
                    indent: format!("{}{STEP}", ctx.indent),
                    ..ctx.clone()
                };
                let mut lines = Vec::new();
                for (i, v) in items.iter().enumerate() {
                    self.path.push(i.to_string());
                    let s = self.node(v, &item);
                    self.path.pop();
                    lines.push(format!("- {}", s?));
                }
                Some(lines.join(&format!("\n{}", ctx.indent)))
            }
            Value::Null => Some("null".into()),
            Value::Bool(b) => Some(b.to_string()),
            Value::Number(n) => number(n),
            Value::String(s) => {
                let style = self
                    .styles
                    .iter()
                    .find(|(p, _)| *p == self.path)
                    .map(|(_, s)| *s);
                string(s, ctx, style)
            }
        }
    }

    /// The key of a pair in a block map, and its context for the value.
    fn key(key: &str, ctx: &Ctx, value: &Value) -> Option<(String, Ctx)> {
        let mut pctx = ctx.pair();
        let k = string(
            key,
            &Ctx {
                implicit_key: true,
                ..pctx.clone()
            },
            None,
        )?;
        if units(&k) > 1024 {
            return None;
        }
        let head = format!("{k}:");
        if !(value.is_object() || value.is_array()) {
            pctx.indent_at_start = Some(units(&head) + 1);
        }
        Some((head, pctx))
    }

    /// stringifyPair in a block map: `key: value`, a collection on the lines after.
    fn pair(&mut self, key: &str, value: &Value, ctx: &Ctx) -> Option<String> {
        let (head, pctx) = Writer::key(key, ctx, value)?;
        let v = self.node(value, &pctx)?;
        let ws = match value {
            Value::Object(_) | Value::Array(_) if v != "{}" && v != "[]" => {
                format!("\n{}", pctx.indent)
            }
            _ if v.is_empty() || v.starts_with('\n') => String::new(),
            _ => " ".into(),
        };
        Some(format!("{head}{ws}{v}"))
    }
}

/// stringifyNumber: JSON.stringify's digits; `None` where JS would write an exponent.
fn number(n: &serde_json::Number) -> Option<String> {
    let s = n.to_string();
    if n.is_i64() || n.is_u64() {
        return (n.as_f64()?.abs() < 1e21).then_some(s);
    }
    let f = n.as_f64()?;
    (f == 0.0 || (f.abs() >= 1e-6 && f.abs() < 1e21) && !s.contains(['e', 'E'])).then_some(s)
}

#[derive(Clone, Copy, PartialEq)]
enum Fold {
    Flow,
    Block,
    Quoted,
}

fn is_ws(c: Option<char>) -> bool {
    matches!(c, Some(' ' | '\n' | '\t'))
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// The indent a scalar's lines take: its context's, else two spaces before a document marker.
fn indent_of(value: &str, ctx: &Ctx) -> String {
    if !ctx.indent.is_empty() {
        ctx.indent.clone()
    } else if has_document_marker(value) {
        STEP.into()
    } else {
        String::new()
    }
}

/// stringifyString, with a node's kept `style`.
fn string(value: &str, ctx: &Ctx, style: Option<Style>) -> Option<String> {
    let mut style = style;
    if style != Some(Style::Double)
        && value
            .chars()
            .any(|c| matches!(c as u32, 0..=8 | 0x0b..=0x1f | 0x7f..=0x9f))
    {
        style = Some(Style::Double);
    }
    Some(match style {
        Some(Style::Folded | Style::Literal) if ctx.implicit_key => quoted(value, ctx),
        Some(Style::Folded | Style::Literal) => block(value, ctx, style),
        Some(Style::Double) => double(value, ctx),
        Some(Style::Single) => single(value, ctx),
        Some(Style::Plain) | None => plain(value, ctx, style),
    })
}

/// `/^(%|---|\.\.\.)/m`
fn has_document_marker(value: &str) -> bool {
    let chars: Vec<char> = value.chars().collect();
    let mut start = true;
    for (i, &c) in chars.iter().enumerate() {
        if start {
            let three: String = chars[i..].iter().take(3).collect();
            if c == '%' || three == "---" || three == "..." {
                return true;
            }
        }
        start = is_line_end(c);
    }
    false
}

fn quoted(value: &str, ctx: &Ctx) -> String {
    if value.contains('"') && !value.contains('\'') {
        single(value, ctx)
    } else {
        double(value, ctx)
    }
}

fn double(value: &str, ctx: &Ctx) -> String {
    let json: Vec<char> = serde_json::to_string(value)
        .unwrap_or_default()
        .chars()
        .collect();
    let indent = indent_of(value, ctx);
    let at = |i: usize| json.get(i).copied();
    let slice = |a: usize, b: usize| {
        json[a.min(json.len())..b.min(json.len())]
            .iter()
            .collect::<String>()
    };
    let mut out = String::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while let Some(mut ch) = at(i) {
        if ch == ' ' && at(i + 1) == Some('\\') && at(i + 2) == Some('n') {
            out += &slice(start, i);
            out += "\\ ";
            i += 1;
            start = i;
            ch = '\\';
        }
        if ch == '\\' {
            match at(i + 1) {
                Some('u') => {
                    out += &slice(start, i);
                    let code = slice(i + 2, i + 6);
                    let escape = match code.as_str() {
                        "0000" => "\\0".to_string(),
                        "0007" => "\\a".into(),
                        "000b" => "\\v".into(),
                        "001b" => "\\e".into(),
                        "0085" => "\\N".into(),
                        "00a0" => "\\_".into(),
                        "2028" => "\\L".into(),
                        "2029" => "\\P".into(),
                        _ if code.starts_with("00") => format!("\\x{}", &code[2..]),
                        _ => slice(i, i + 6),
                    };
                    out += &escape;
                    i += 5;
                    start = i + 1;
                }
                Some('n') => {
                    if ctx.implicit_key || at(i + 2) == Some('"') || json.len() < 40 {
                        i += 1;
                    } else {
                        // Folding eats the first newline.
                        out += &slice(start, i);
                        out += "\n\n";
                        while at(i + 2) == Some('\\')
                            && at(i + 3) == Some('n')
                            && at(i + 4) != Some('"')
                        {
                            out.push('\n');
                            i += 2;
                        }
                        out += &indent;
                        if at(i + 2) == Some(' ') {
                            out.push('\\');
                        }
                        i += 1;
                        start = i + 1;
                    }
                }
                _ => i += 1,
            }
        }
        i += 1;
    }
    let s = if start > 0 {
        out + &slice(start, json.len())
    } else {
        json.iter().collect()
    };
    if ctx.implicit_key {
        return s;
    }
    fold(&s, &indent, Fold::Quoted, ctx.indent_at_start, &mut false)
}

fn single(value: &str, ctx: &Ctx) -> String {
    let around_newline = ["\n ", "\n\t", " \n", "\t\n"]
        .iter()
        .any(|p| value.contains(p));
    if (ctx.implicit_key && value.contains('\n')) || around_newline {
        return double(value, ctx);
    }
    let indent = indent_of(value, ctx);
    let res = format!(
        "'{}'",
        newline_runs(&value.replace('\'', "''"), &format!("\n{indent}"))
    );
    if ctx.implicit_key {
        return res;
    }
    fold(&res, &indent, Fold::Flow, ctx.indent_at_start, &mut false)
}

/// `s.replace(/\n+/g, `$&${after}`)`: each run of newlines followed by `after`.
fn newline_runs(s: &str, after: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '\n' && chars.peek() != Some(&'\n') {
            out += after;
        }
    }
    out
}

fn line_length_over_limit(value: &[char], indent: i64) -> bool {
    let limit = WIDTH - indent;
    let len = value.len() as i64;
    if len <= limit {
        return false;
    }
    let mut start = 0i64;
    for (i, &c) in value.iter().enumerate() {
        let i = i as i64;
        if c == '\n' {
            if i - start > limit {
                return true;
            }
            start = i + 1;
            if len - start <= limit {
                return false;
            }
        }
    }
    true
}

/// blockString: `|` or `>` with its chomping and indent indicators.
fn block(value: &str, ctx: &Ctx, style: Option<Style>) -> String {
    let chars: Vec<char> = value.chars().collect();
    // A last line of only whitespace reads back only when quoted (`/\n[\t ]+$/`).
    if let Some(nl) = chars.iter().rposition(|&c| c == '\n')
        && nl + 1 < chars.len()
        && chars[nl + 1..].iter().all(|&c| c == ' ' || c == '\t')
    {
        return quoted(value, ctx);
    }
    let indent = indent_of(value, ctx);
    let literal = match style {
        Some(Style::Folded) => false,
        Some(Style::Literal) => true,
        _ => !line_length_over_limit(&chars, units(&indent)),
    };
    if chars.is_empty() {
        return if literal { "|\n" } else { ">\n" }.into();
    }
    let mut end_start = chars.len();
    while end_start > 0 && matches!(chars[end_start - 1], '\n' | '\t' | ' ') {
        end_start -= 1;
    }
    let mut end: Vec<char> = chars[end_start..].to_vec();
    let chomp = match end.iter().position(|&c| c == '\n') {
        None => "-",
        Some(p) if end_start == 0 || p != end.len() - 1 => "+",
        _ => "",
    };
    let mut body: Vec<char> = chars[..end_start].to_vec();
    let mut end_text = String::new();
    if end.last() == Some(&'\n') {
        end.pop();
    }
    // blockEndNewlines: a run of newlines not at the end gets the indent after it.
    for (i, &c) in end.iter().enumerate() {
        end_text.push(c);
        if c == '\n' && end.get(i + 1).is_some_and(|&n| n != '\n') {
            end_text += &indent;
        }
    }
    let mut start_with_space = false;
    let mut start_len = 0;
    for (i, &c) in body.iter().enumerate() {
        match c {
            ' ' => start_with_space = true,
            '\n' => start_len = i + 1,
            _ => break,
        }
    }
    let rest = body.split_off(start_len);
    let start_text = newline_runs(&body.iter().collect::<String>(), &indent);
    let body: String = rest.iter().collect();
    let size = if indent.is_empty() { "1" } else { "2" };
    let header = format!("{}{chomp}", if start_with_space { size } else { "" });
    if !literal {
        let folded = newline_runs(&more_indented(&newline_runs_before(&body)), &indent);
        let mut overflow = false;
        let text = format!("{start_text}{folded}{end_text}");
        let start = Some(units(&ctx.indent));
        let out = fold(&text, &indent, Fold::Block, start, &mut overflow);
        if !overflow || style == Some(Style::Folded) {
            return format!(">{header}\n{indent}{out}");
        }
    }
    let body = newline_runs(&body, &indent);
    format!("|{header}\n{indent}{start_text}{body}{end_text}")
}

/// `s.replace(/\n+/g, '\n$&')`: one more newline before each run of them.
fn newline_runs_before(s: &str) -> String {
    let mut out = String::new();
    let mut prev = '\0';
    for c in s.chars() {
        if c == '\n' && prev != '\n' {
            out.push('\n');
        }
        out.push(c);
        prev = c;
    }
    out
}

/// `.replace(/(?:^|\n)([\t ].*)(?:([\n\t ]*)\n(?![\n\t ]))?/g, '$1$2')`: a more-indented line
/// keeps its line breaks unfolded.
fn more_indented(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let tab_or_space = |i: usize| c.get(i).is_some_and(|&x| x == ' ' || x == '\t');
    let mut out = String::new();
    let mut p = 0;
    while p < c.len() {
        let line = if p == 0 && tab_or_space(0) {
            Some(0)
        } else if c[p] == '\n' && tab_or_space(p + 1) {
            Some(p + 1)
        } else {
            None
        };
        let Some(g1) = line else {
            out.push(c[p]);
            p += 1;
            continue;
        };
        let mut e = g1;
        while e < c.len() && !is_line_end(c[e]) {
            e += 1;
        }
        out.extend(&c[g1..e]);
        let mut w = e;
        while w < c.len() && matches!(c[w], '\n' | '\t' | ' ') {
            w += 1;
        }
        if w > e && c[w - 1] == '\n' {
            out.extend(&c[e..w - 1]);
            p = w;
        } else {
            p = e;
        }
    }
    out
}

fn plain(value: &str, ctx: &Ctx, style: Option<Style>) -> String {
    if ctx.implicit_key && value.contains('\n') {
        return quoted(value, ctx);
    }
    if not_plain(value) {
        return if ctx.implicit_key || !value.contains('\n') {
            quoted(value, ctx)
        } else {
            block(value, ctx, style)
        };
    }
    if !ctx.implicit_key && style != Some(Style::Plain) && value.contains('\n') {
        return block(value, ctx, style);
    }
    if has_document_marker(value) {
        if ctx.indent.is_empty() {
            return block(value, ctx, style);
        } else if ctx.implicit_key && ctx.indent == STEP {
            return quoted(value, ctx);
        }
    }
    let s = newline_runs(value, &format!("\n{}", ctx.indent));
    if reads_as_other(&s) {
        return quoted(value, ctx);
    }
    if ctx.implicit_key {
        return s;
    }
    fold(&s, &ctx.indent, Fold::Flow, ctx.indent_at_start, &mut false)
}

/// What a plain scalar cannot start with (an indicator, or `?` or `-` alone or before a space),
/// hold (`: `, ` #`, a space around a newline) or end with (a space or `:`).
fn not_plain(v: &str) -> bool {
    let c: Vec<char> = v.chars().collect();
    let Some(&first) = c.first() else {
        return false;
    };
    if "\n\t ,[]{}#&*!|>'\"%@`".contains(first) {
        return true;
    }
    if (first == '?' || first == '-') && (c.len() == 1 || matches!(c[1], ' ' | '\t')) {
        return true;
    }
    let inside = c.windows(2).any(|w| {
        (matches!(w[0], '\n' | ':') && matches!(w[1], ' ' | '\t'))
            || (matches!(w[0], ' ' | '\t') && w[1] == '\n')
            || (matches!(w[0], '\n' | '\t' | ' ') && w[1] == '#')
    });
    inside || matches!(c.last(), Some('\n' | '\t' | ' ' | ':'))
}

/// Whether a core schema tag other than text reads `s` back: null, bool, int or float.
fn reads_as_other(s: &str) -> bool {
    let digits = |x: &[u8]| !x.is_empty() && x.iter().all(u8::is_ascii_digit);
    let strip_sign = |x: &[u8]| -> Vec<u8> {
        match x.first() {
            Some(b'+' | b'-') => x[1..].to_vec(),
            _ => x.to_vec(),
        }
    };
    if matches!(
        s,
        "" | "~"
            | "null"
            | "Null"
            | "NULL"
            | "true"
            | "True"
            | "TRUE"
            | "false"
            | "False"
            | "FALSE"
            | ".nan"
            | ".NaN"
            | ".NAN"
    ) {
        return true;
    }
    let radix = |prefix: &str, ok: fn(&u8) -> bool| {
        s.strip_prefix(prefix)
            .is_some_and(|r| !r.is_empty() && r.as_bytes().iter().all(ok))
    };
    if radix("0o", |d| (b'0'..=b'7').contains(d)) || radix("0x", u8::is_ascii_hexdigit) {
        return true;
    }
    let u = strip_sign(s.as_bytes());
    if digits(&u) || matches!(u.as_slice(), b".inf" | b".Inf" | b".INF") {
        return true;
    }
    // `[-+]?(?:\.[0-9]+|[0-9]+(?:\.[0-9]*)?)[eE][-+]?[0-9]+` and `[-+]?(?:\.[0-9]+|[0-9]+\.[0-9]*)`
    let mantissa = |m: &[u8], need_dot: bool| -> bool {
        if let Some(f) = m.strip_prefix(b".") {
            return digits(f);
        }
        match m.iter().position(|&x| x == b'.') {
            Some(d) => digits(&m[..d]) && m[d + 1..].iter().all(u8::is_ascii_digit),
            None => !need_dot && digits(m),
        }
    };
    if let Some(e) = u.iter().position(|&x| x == b'e' || x == b'E') {
        return mantissa(&u[..e], false) && digits(&strip_sign(&u[e + 1..]));
    }
    mantissa(&u, true)
}

/// foldFlowLines: lines kept to 80 columns, split at a space between two non-spaces (or, quoted,
/// anywhere with an escaped break).
fn fold(
    text: &str,
    indent: &str,
    mode: Fold,
    indent_at_start: Option<i64>,
    overflowed: &mut bool,
) -> String {
    // One slot per UTF-16 unit: a character past U+FFFF takes two, its second a NUL (which never
    // reaches a fold raw: a control character makes the scalar double-quoted, escaped).
    let t: Vec<char> = text
        .chars()
        .flat_map(|c| [Some(c), (c as u32 > 0xFFFF).then_some('\0')])
        .flatten()
        .collect();
    let at = |i: i64| usize::try_from(i).ok().and_then(|i| t.get(i).copied());
    let ind = units(indent);
    let end_step = (1 + MIN_CONTENT).max(1 + WIDTH - ind);
    let len = t.len() as i64;
    if len <= end_step {
        return text.into();
    }
    let mut folds: Vec<i64> = Vec::new();
    let mut escaped: Vec<i64> = Vec::new();
    let mut end = WIDTH - ind;
    if let Some(start) = indent_at_start {
        if start > WIDTH - 2.max(MIN_CONTENT) {
            folds.push(0);
        } else {
            end = WIDTH - start;
        }
    }
    let mut split: Option<i64> = None;
    let mut prev: Option<char> = None;
    let mut overflow = false;
    let mut i: i64 = -1;
    let (mut esc_start, mut esc_end) = (-1i64, -1i64);
    if mode == Fold::Block {
        i = more_indented_lines(&t, i, ind);
        if i != -1 {
            end = i + end_step;
        }
    }
    loop {
        i += 1;
        let Some(first) = at(i) else { break };
        let mut ch = Some(first);
        if mode == Fold::Quoted && first == '\\' {
            esc_start = i;
            i += match at(i + 1) {
                Some('x') => 3,
                Some('u') => 5,
                Some('U') => 9,
                _ => 1,
            };
            esc_end = i;
        }
        if first == '\n' {
            if mode == Fold::Block {
                i = more_indented_lines(&t, i, ind);
            }
            end = i + ind + end_step;
            split = None;
        } else {
            if first == ' ' && prev.is_some() && !is_ws(prev) {
                let next = at(i + 1);
                if next.is_some() && !is_ws(next) {
                    split = Some(i);
                }
            }
            if i >= end {
                if let Some(s) = split.filter(|&s| s != 0) {
                    folds.push(s);
                    end = s + end_step;
                    split = None;
                } else if mode == Fold::Quoted {
                    // Whitespace at the end may stretch past the width.
                    while prev == Some(' ') || prev == Some('\t') {
                        prev = ch;
                        i += 1;
                        ch = at(i);
                        overflow = true;
                    }
                    let j = if i > esc_end + 1 {
                        i - 2
                    } else {
                        esc_start - 1
                    };
                    if escaped.contains(&j) {
                        return text.into();
                    }
                    folds.push(j);
                    escaped.push(j);
                    end = j + end_step;
                    split = None;
                } else {
                    overflow = true;
                }
            }
        }
        prev = ch;
    }
    if overflow {
        *overflowed = true;
    }
    if folds.is_empty() {
        return text.into();
    }
    let slice = |a: i64, b: i64| {
        let (a, b) = (a.clamp(0, len) as usize, b.clamp(0, len) as usize);
        t[a..b.max(a)]
            .iter()
            .filter(|c| **c != '\0')
            .collect::<String>()
    };
    let mut res = slice(0, folds[0]);
    for (k, &f) in folds.iter().enumerate() {
        let e = match folds.get(k + 1) {
            Some(&n) if n != 0 => n,
            _ => len,
        };
        if f == 0 {
            res = format!("\n{indent}{}", slice(0, e));
        } else {
            if mode == Fold::Quoted && escaped.contains(&f) {
                res.extend(Some(t[f as usize]).filter(|c| *c != '\0'));
                res.push('\\');
            }
            res += &format!("\n{indent}{}", slice(f + 1, e));
        }
    }
    res
}

/// consumeMoreIndentedLines: the index of the last newline of the more-indented lines from `i + 1`.
fn more_indented_lines(t: &[char], mut i: i64, indent: i64) -> i64 {
    let at = |i: i64| usize::try_from(i).ok().and_then(|i| t.get(i).copied());
    let mut end = i;
    let mut start = i + 1;
    let mut ch = at(start);
    while ch == Some(' ') || ch == Some('\t') {
        if i < start + indent {
            i += 1;
            ch = at(i);
        } else {
            loop {
                i += 1;
                ch = at(i);
                if ch.is_none() || ch == Some('\n') {
                    break;
                }
            }
            end = i;
            start = i + 1;
            ch = at(start);
        }
    }
    end
}

#[cfg(test)]
mod astral {
    #[test]
    fn a_character_past_u_ffff_folds_as_two_units() {
        let s = format!(
            "{} word {} tail end of it and more words to fold over the line",
            "\u{1F600}".repeat(30),
            "\u{1F600}".repeat(50)
        );
        let value = serde_json::json!({"a": s, "b": "x\u{1F600}y"});
        assert_eq!(
            super::document(&value, None).as_deref(),
            Some(
                "a: \u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600} word\n  \u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\n  tail end of it and more words to fold over the line\nb: x\u{1F600}y\n"
            )
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn writes_the_config_init_writes() {
        let text = include_str!("../fixtures/config.yaml");
        let value = crate::yaml::parse(text).unwrap();
        let body = text.split_once("\n\n").map_or(text, |(_, b)| b);
        assert_eq!(document(&value, None).unwrap(), body);
    }

    #[test]
    fn quotes_what_would_read_back_as_another_type() {
        let v = json!({"a": "true", "b": "", "c": "1.5", "d": "x: y", "e": "it's \"q\"", "f": "- a", "g": [], "h": {}});
        assert_eq!(
            document(&v, Some("hi")).unwrap(),
            "# hi\n\na: \"true\"\nb: \"\"\nc: \"1.5\"\nd: \"x: y\"\ne: it's \"q\"\nf: \"- a\"\ng: []\nh: {}\n"
        );
    }
}
