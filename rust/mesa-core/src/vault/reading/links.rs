//! A note's links as vault/links.ts reads them (with lib/code-fence.ts): the wikilinks and
//! relative Markdown links its body writes outside code, and the vault item each one leads to, found
//! the way Obsidian finds it. Offsets are bytes into the body; code is blanked byte for byte, so
//! they line up with the body as core's UTF-16 offsets line up with its string.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

/// One link as the body writes it, with where it leads.
pub struct Link {
    /// As written, from the body.
    pub text: String,
    /// Its first byte in the body, and the byte after its last.
    pub start: usize,
    pub end: usize,
    /// `syntax`: a Markdown link, not a wikilink.
    pub markdown: bool,
    pub embed: bool,
    pub target: String,
    pub subpath: Option<String>,
    pub alias: Option<String>,
    pub resolution: Resolution,
}

impl Link {
    /// `VaultLink` as core writes it: offsets in UTF-16 units of `body`, the link's own body.
    pub fn json(&self, body: &str) -> Value {
        let units = |b: usize| body[..b].encode_utf16().count();
        let mut m = Map::new();
        m.insert("text".into(), json!(self.text));
        m.insert("start".into(), json!(units(self.start)));
        m.insert("end".into(), json!(units(self.end)));
        let syntax = if self.markdown {
            "markdown"
        } else {
            "wikilink"
        };
        m.insert("syntax".into(), json!(syntax));
        m.insert("embed".into(), json!(self.embed));
        m.insert("target".into(), json!(self.target));
        if let Some(subpath) = &self.subpath {
            m.insert("subpath".into(), json!(subpath));
        }
        if let Some(alias) = &self.alias {
            m.insert("alias".into(), json!(alias));
        }
        match &self.resolution {
            Resolution::Resolved(path) => {
                m.insert("status".into(), json!("resolved"));
                m.insert("path".into(), json!(path));
            }
            Resolution::Broken => {
                m.insert("status".into(), json!("broken"));
            }
            Resolution::Ambiguous(candidates) => {
                m.insert("status".into(), json!("ambiguous"));
                m.insert("candidates".into(), json!(candidates));
            }
        }
        Value::Object(m)
    }
}

pub enum Resolution {
    Resolved(String),
    Broken,
    Ambiguous(Vec<String>),
}

/// `LinkIndex`: the vault's paths, keyed the ways a link names one.
pub struct Index {
    by_path: HashMap<String, String>,
    by_name: HashMap<String, Vec<String>>,
}

use crate::shared::formats::schema::{is_js_space as js_space, js_trim};

/// Leading spaces (not tabs), when there are at most three: the ` {0,3}` the block rules start with.
fn up_to_three(s: &str) -> Option<&str> {
    let rest = s.trim_start_matches(' ');
    (s.len() - rest.len() <= 3).then_some(rest)
}

/// code-fence.ts FENCE: the run of three or more backticks or tildes a line starts with, and the
/// rest of the line.
fn fence(line: &str) -> Option<(char, usize, &str)> {
    let rest = up_to_three(line)?;
    let c = rest.chars().next().filter(|c| *c == '\x60' || *c == '~')?;
    let after = rest.trim_start_matches(c);
    let run = rest.len() - after.len();
    (run >= 3).then_some((c, run, after))
}

/// `opensFence`: the marker of the block a line opens; a backtick fence's info has no backtick.
fn opens_fence(line: &str) -> Option<(char, usize)> {
    let (c, run, after) = fence(line)?;
    (c != '\x60' || !after.contains('\x60')).then_some((c, run))
}

/// `closesFence`.
fn closes_fence(line: &str, (c, run): (char, usize)) -> bool {
    fence(line).is_some_and(|(found, n, after)| found == c && n >= run && js_trim(after).is_empty())
}

fn thematic_break(content: &str) -> bool {
    let Some(rest) = up_to_three(content) else {
        return false;
    };
    let Some(c) = rest.chars().next().filter(|c| matches!(c, '*' | '-' | '_')) else {
        return false;
    };
    rest.chars().all(|x| x == c || x == ' ' || x == '\t') && rest.matches(c).count() >= 3
}

fn setext_heading(content: &str) -> bool {
    let Some(rest) = up_to_three(content) else {
        return false;
    };
    let Some(c) = rest.chars().next().filter(|c| matches!(c, '=' | '-')) else {
        return false;
    };
    rest.trim_start_matches(c)
        .chars()
        .all(|x| x == ' ' || x == '\t')
}

fn atx_heading(content: &str) -> bool {
    let Some(rest) = up_to_three(content) else {
        return false;
    };
    let after = rest.trim_start_matches('#');
    let hashes = rest.len() - after.len();
    (1..=6).contains(&hashes) && after.chars().next().is_none_or(js_space)
}

/// A list item's marker and the spaces after it: its length, in ASCII bytes.
fn list_marker(content: &str) -> Option<usize> {
    let rest = up_to_three(content)?;
    let lead = content.len() - rest.len();
    let marker = if rest.starts_with(['-', '+', '*']) {
        1
    } else {
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        (digits > 0 && rest[digits..].starts_with(['.', ')'])).then_some(digits + 1)?
    };
    let spaces = rest[marker..].len() - rest[marker..].trim_start_matches(' ').len();
    (spaces > 0).then_some(lead + marker + spaces)
}

fn blank(text: &str) -> String {
    " ".repeat(text.len())
}

/// `line.replace(CODE_SPAN, blank)`: `/(\x60+).*?\1/g`, the backtick run trying its longest first.
fn blank_code_spans(line: &str) -> String {
    let cs: Vec<char> = line.chars().collect();
    let terminator = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < cs.len() {
        let run = cs[i..].iter().take_while(|c| **c == '\x60').count();
        let end = (1..=run).rev().find_map(|k| {
            let mut j = i + k;
            while j + k <= cs.len() {
                if cs[j..j + k].iter().all(|c| *c == '\x60') {
                    return Some(j + k);
                }
                if terminator(cs[j]) {
                    return None;
                }
                j += 1;
            }
            None
        });
        match end {
            Some(end) => {
                out.extend(
                    cs[i..end]
                        .iter()
                        .flat_map(|c| std::iter::repeat_n(' ', c.len_utf8())),
                );
                i = end;
            }
            None => {
                out.push(cs[i]);
                i += 1;
            }
        }
    }
    out
}

/// `content.slice(n)` in UTF-16 units; `None` when the cut falls inside a surrogate pair.
fn slice_units(s: &str, n: usize) -> Option<&str> {
    let mut units = 0;
    for (at, c) in s.char_indices() {
        if units == n {
            return Some(&s[at..]);
        }
        units += c.len_utf16();
        if units > n {
            return None;
        }
    }
    Some("")
}

/// `outsideCode`: the body with fenced and indented code blocks and inline code blanked, byte for
/// byte. `None` where this cannot cut a line as JS would.
pub fn outside_code(body: &str) -> Option<String> {
    let mut fenced: Option<(char, usize)> = None;
    let mut paragraph = false;
    let mut list_indent = 0;
    let mut lines = Vec::new();
    for line in body.split('\n') {
        if let Some(marker) = fenced {
            if closes_fence(line, marker) {
                fenced = None;
            }
            lines.push(blank(line));
            continue;
        }
        if let Some(marker) = opens_fence(line) {
            fenced = Some(marker);
            paragraph = false;
            lines.push(blank(line));
            continue;
        }
        let rest = line.trim_start_matches([' ', '\t']);
        let mut indent = 0;
        for space in line[..line.len() - rest.len()].chars() {
            indent += if space == '\t' { 4 - indent % 4 } else { 1 };
        }
        let filled = !js_trim(line).is_empty();
        if filled && indent < list_indent {
            list_indent = 0;
        }
        let spread = format!("{}{rest}", " ".repeat(indent));
        let content = slice_units(&spread, list_indent)?;
        let block_end = thematic_break(content)
            || (paragraph && setext_heading(content))
            || atx_heading(content);
        if !block_end && let Some(marker) = list_marker(content) {
            list_indent += marker;
        }
        if content.starts_with("    ") && !paragraph {
            lines.push(blank(line));
            continue;
        }
        paragraph = filled && !block_end;
        lines.push(blank_code_spans(line));
    }
    Some(lines.join("\n"))
}

/// `decodeURIComponent`, or the text unchanged where it would throw.
fn decode(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = text.get(i + 1..i + 3).and_then(|h| {
                h.bytes()
                    .all(|c| c.is_ascii_hexdigit())
                    .then(|| u8::from_str_radix(h, 16).ok())?
            });
            let Some(byte) = hex else {
                return text.to_owned();
            };
            out.push(byte);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// `named`: the target before the first `#` and the subpath after it, each read and trimmed, and
/// the alias trimmed; an empty subpath or alias is none.
fn named(name: &str, alias: &str, read: impl Fn(&str) -> String) -> Named {
    let (before, after) = name
        .split_once('#')
        .map_or((name, None), |(t, s)| (t, Some(s)));
    let filled = |s: &str| Some(s.to_owned()).filter(|s| !s.is_empty());
    Named {
        target: js_trim(&read(before)).to_owned(),
        subpath: after.and_then(|s| filled(js_trim(&read(s)))),
        alias: filled(js_trim(alias)),
    }
}

struct Named {
    target: String,
    subpath: Option<String>,
    alias: Option<String>,
}

/// One link `parseLinks` found: its text, byte span, syntax (markdown or not), embed, and names.
struct Parsed {
    text: String,
    start: usize,
    end: usize,
    markdown: bool,
    embed: bool,
    named: Named,
}

/// `URL`: a scheme (`https:`, `mailto:`) or a protocol-relative `//`.
fn is_url(path: &str) -> bool {
    if path.starts_with("//") {
        return true;
    }
    let mut chars = path.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars
            .take_while(|c| *c != ':')
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
        && path.contains(':')
}

/// `parseLinks`: every link outside code, no URL.
fn parse_links(body: &str) -> Option<Vec<Parsed>> {
    let shown = outside_code(body)?;
    let s = shown.as_bytes();
    let class_end = |from: usize, stop: &[u8]| {
        from + s[from..].iter().take_while(|c| !stop.contains(c)).count()
    };
    let mut links = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let open = i + usize::from(s[i] == b'!');
        let mut found = None;
        if s[open..].starts_with(b"[[") {
            let end = class_end(open + 2, b"[]\n");
            if end > open + 2 && s[end..].starts_with(b"]]") {
                found = Some((end + 2, None, &shown[open + 2..end], ""));
            }
        }
        if found.is_none() && s.get(open) == Some(&b'[') {
            let words = class_end(open + 1, b"[]\n");
            if s[words..].starts_with(b"](") {
                let dest = class_end(words + 2, b"()\n");
                if s.get(dest) == Some(&b')') {
                    let shown_words = &shown[open + 1..words];
                    found = Some((dest + 1, Some(&shown[words + 2..dest]), "", shown_words));
                }
            }
        }
        let Some((end, destination, inner, words)) = found else {
            i += 1;
            continue;
        };
        let text = body.get(i..end)?.to_owned();
        let at = |markdown, named| Parsed {
            text: text.clone(),
            start: i,
            end,
            markdown,
            embed: s[i] == b'!',
            named,
        };
        match destination {
            None => {
                // A table cell escapes the alias bar as `\|`.
                let inner = inner.replace("\\|", "|");
                let (name, alias) = inner.split_once('|').unwrap_or((&inner, ""));
                links.push(at(false, named(name, alias, str::to_owned)));
            }
            Some(destination) => {
                let raw = js_trim(destination);
                let path = match raw.strip_prefix('<').and_then(|r| r.split_once('>')) {
                    Some((inside, _)) => inside,
                    None => raw.split(js_space).next().unwrap_or(""),
                };
                if !is_url(path) {
                    links.push(at(true, named(path, words, decode)));
                }
            }
        }
        i = end;
    }
    Some(links)
}

/// `linkIndex`.
pub fn index(paths: &[&str]) -> Index {
    let mut by_path = HashMap::new();
    let mut by_name: HashMap<String, Vec<String>> = HashMap::new();
    for path in paths {
        let key = path.to_lowercase();
        by_path
            .entry(key.clone())
            .or_insert_with(|| path.to_string());
        let name = key.rsplit('/').next().unwrap_or(&key).to_owned();
        by_name.entry(name).or_default().push(path.to_string());
    }
    Index { by_path, by_name }
}

impl Index {
    fn exact(&self, path: &str) -> Option<String> {
        let key = path.to_lowercase();
        self.by_path
            .get(&key)
            .or_else(|| self.by_path.get(&format!("{key}.md")))
            .cloned()
    }
}

/// `beside`: `target` from the folder of `from`; `None` when it climbs out of the vault.
fn beside(from: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        if part == ".." {
            parts.pop().filter(|p| !p.is_empty())?;
        } else if !part.is_empty() && part != "." {
            parts.push(part);
        }
    }
    Some(parts.join("/"))
}

/// `resolve`.
fn resolve(index: &Index, from: &str, markdown: bool, target: &str) -> Resolution {
    if target.is_empty() {
        return Resolution::Resolved(from.to_owned());
    }
    let relative = target.starts_with("./") || target.starts_with("../");
    if relative || markdown {
        if let Some(path) = beside(from, target).and_then(|near| index.exact(&near)) {
            return Resolution::Resolved(path);
        }
        if relative {
            return Resolution::Broken;
        }
    }
    let target = target.trim_start_matches('/');
    if let Some(path) = index.exact(target) {
        return Resolution::Resolved(path);
    }
    let key = target.to_lowercase();
    let name = key.rsplit('/').next().unwrap_or(&key);
    let mut same: Vec<String> = [name.to_owned(), format!("{name}.md")]
        .iter()
        .flat_map(|n| index.by_name.get(n).cloned().unwrap_or_default())
        .collect();
    if key.contains('/') {
        let ends = [format!("/{key}"), format!("/{key}.md")];
        same.retain(|p| {
            let lower = p.to_lowercase();
            ends.iter().any(|e| lower.ends_with(e.as_str()))
        });
    }
    match same.len() {
        0 => Resolution::Broken,
        1 => Resolution::Resolved(same.remove(0)),
        _ => {
            same.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            Resolution::Ambiguous(same)
        }
    }
}

/// `resolveLinks`: every link the body of the note at `from` writes, with where it leads.
pub fn resolve_links(index: &Index, from: &str, body: &str) -> Option<Vec<Link>> {
    Some(
        parse_links(body)?
            .into_iter()
            .map(|p| Link {
                resolution: resolve(index, from, p.markdown, &p.named.target),
                text: p.text,
                start: p.start,
                end: p.end,
                markdown: p.markdown,
                embed: p.embed,
                target: p.named.target,
                subpath: p.named.subpath,
                alias: p.named.alias,
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets(body: &str) -> Vec<String> {
        parse_links(body)
            .unwrap()
            .into_iter()
            .map(|l| l.named.target)
            .collect()
    }

    #[test]
    fn links_outside_code_only() {
        assert_eq!(
            targets(
                "[[a#h|x]] ![[b.png]] [c](../c%20d.md) [u](https://x)\n\x60[[no]]\x60\n\x60\x60\x60\n[[no]]\n\x60\x60\x60\n    [[no]]\n- [[li]]"
            ),
            ["a", "b.png", "../c d.md", "li"]
        );
        assert_eq!(targets("\x60\x60a\x60 [[x]]"), ["x"]);
        assert_eq!(
            targets("[x](<a b.md> \"t\") [[]] [[a\\|b]]"),
            ["a b.md", "a"]
        );
    }

    #[test]
    fn resolves_as_obsidian_does() {
        let idx = index(&["wiki/a.md", "wiki/b/a.md", "projects/p.md", "raw/x.png"]);
        let r = |from: &str, md: bool, t: &str| match resolve(&idx, from, md, t) {
            Resolution::Resolved(p) => p,
            Resolution::Broken => "broken".into(),
            Resolution::Ambiguous(c) => c.join(","),
        };
        assert_eq!(r("wiki/n.md", false, "a"), "wiki/a.md,wiki/b/a.md");
        assert_eq!(r("wiki/n.md", false, "b/a"), "wiki/b/a.md");
        assert_eq!(r("wiki/n.md", true, "a.md"), "wiki/a.md");
        assert_eq!(r("wiki/n.md", false, "./zz"), "broken");
        assert_eq!(r("wiki/n.md", false, "X.PNG"), "raw/x.png");
        assert_eq!(r("wiki/n.md", false, "../../a"), "broken");
    }
}
