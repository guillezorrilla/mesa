//! Turndown 7.2.4 with Defuddle's options and rules (markdown.ts `createMarkdownContent`) over the
//! tree Defuddle hands it, as domino reparses its HTML: whitespace collapsed, each node replaced by
//! the first rule that takes it, then Defuddle's clean-up of the Markdown. Rules that no vouched
//! node reaches (callouts, math, footnotes, figures, embeds, highlights, buttons) are left out.

use crate::dom::Dom;
use crate::js;
use crate::standardize::direct_table_child;

const BLOCK: &[&str] = &[
    "address",
    "article",
    "aside",
    "audio",
    "blockquote",
    "body",
    "canvas",
    "center",
    "dd",
    "dir",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "frameset",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hgroup",
    "hr",
    "html",
    "isindex",
    "li",
    "main",
    "menu",
    "nav",
    "noframes",
    "noscript",
    "ol",
    "output",
    "p",
    "pre",
    "section",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "ul",
];
const VOID: &[&str] = &[
    "area", "base", "br", "col", "command", "embed", "hr", "img", "input", "keygen", "link",
    "meta", "param", "source", "track", "wbr",
];
const MEANINGFUL_WHEN_BLANK: &[&str] = &[
    "a", "table", "thead", "tbody", "tfoot", "th", "td", "iframe", "script", "audio", "video",
];

fn is_block(d: &Dom, n: usize) -> bool {
    d.is_element(n) && BLOCK.contains(&d.tag(n))
}

fn is_pre(d: &Dom, n: usize) -> bool {
    matches!(d.tag(n), "pre" | "code")
}

/// `turndownService.turndown` of these nodes as the children of a fresh root (copies).
pub fn turndown(d: &mut Dom, nodes: &[usize]) -> Option<String> {
    if nodes.is_empty() {
        return Some(String::new());
    }
    let root = d.element("x-turndown");
    for &n in nodes {
        let copy = d.clone_node(n);
        d.append(root, copy);
    }
    collapse_whitespace(d, root);
    let output = process(d, root, false)?;
    // postProcess: referenceLink's append (nothing), then the edges trimmed.
    let output = join(&output, "");
    let output = output.trim_start_matches(['\t', '\r', '\n']);
    Some(
        output
            .trim_end_matches(|c| matches!(c, '\t' | '\r' | '\n') || js::is_space(c))
            .to_owned(),
    )
}

/// collapse-whitespace.js, with `pre` and `code` kept as they are.
fn collapse_whitespace(d: &mut Dom, element: usize) {
    if d.first_child(element).is_none() || is_pre(d, element) {
        return;
    }
    let mut prev_text: Option<usize> = None;
    let mut keep_leading = false;
    let mut prev: Option<usize> = None;
    let mut node = next(d, prev, element);
    while node != element {
        if d.is_text(node) {
            let mut text = String::new();
            let mut in_ws = false;
            for c in d.data(node).chars() {
                if matches!(c, ' ' | '\r' | '\n' | '\t') {
                    if !in_ws {
                        text.push(' ');
                    }
                    in_ws = true;
                } else {
                    text.push(c);
                    in_ws = false;
                }
            }
            let prev_space = prev_text.is_none_or(|p| d.data(p).ends_with(' '));
            if prev_space && !keep_leading && text.starts_with(' ') {
                text.remove(0);
            }
            if text.is_empty() {
                node = remove(d, node);
                continue;
            }
            d.set_data(node, text);
            prev_text = Some(node);
        } else if is_block(d, node) || d.tag(node) == "br" {
            if let Some(p) = prev_text {
                let t = d.data(p).strip_suffix(' ').unwrap_or(d.data(p)).to_owned();
                d.set_data(p, t);
            }
            prev_text = None;
            keep_leading = false;
        } else if VOID.contains(&d.tag(node)) || is_pre(d, node) {
            prev_text = None;
            keep_leading = true;
        } else if prev_text.is_some() {
            keep_leading = false;
        }
        let next_node = next(d, prev, node);
        prev = Some(node);
        node = next_node;
    }
    if let Some(p) = prev_text {
        let t = d.data(p).strip_suffix(' ').unwrap_or(d.data(p)).to_owned();
        d.set_data(p, t.clone());
        if t.is_empty() {
            remove(d, p);
        }
    }
}

fn remove(d: &mut Dom, node: usize) -> usize {
    let next = d.next_sibling(node).or(d.parent(node)).unwrap_or(node);
    d.remove(node);
    next
}

fn next(d: &Dom, prev: Option<usize>, current: usize) -> usize {
    let up = || {
        d.next_sibling(current)
            .or(d.parent(current))
            .unwrap_or(current)
    };
    if prev.is_some_and(|p| d.parent(p) == Some(current)) || is_pre(d, current) {
        return up();
    }
    d.first_child(current).unwrap_or_else(up)
}

fn join(output: &str, replacement: &str) -> String {
    let s1 = output.trim_end_matches('\n');
    let s2 = replacement.trim_start_matches('\n');
    let nls = (output.len() - s1.len()).max(replacement.len() - s2.len());
    format!("{s1}{}{s2}", &"\n\n"[..nls.min(2)])
}

fn process(d: &mut Dom, parent: usize, parent_code: bool) -> Option<String> {
    let mut output = String::new();
    for node in d.children(parent) {
        let replacement = if d.is_text(node) {
            if parent_code {
                d.data(node).to_owned()
            } else {
                escape(d.data(node))
            }
        } else {
            replacement_for(d, node, parent_code)?
        };
        output = join(&output, &replacement);
    }
    Some(output)
}

/// Turndown's `escape` (its markdownEscapes, in order) and Defuddle's escape of tag-like `<`.
fn escape(s: &str) -> String {
    let mut s = s.replace('\\', "\\\\").replace('*', "\\*");
    if s.starts_with('-') {
        s.insert(0, '\\');
    }
    if s.starts_with("+ ") {
        s.insert(0, '\\');
    }
    if s.starts_with('=') {
        s.insert(0, '\\');
    }
    let hashes = s.chars().take_while(|&c| c == '#').count();
    if (1..=6).contains(&hashes) && s[hashes..].starts_with(' ') {
        s.insert(0, '\\');
    }
    s = s.replace('`', "\\`");
    if s.starts_with("~~~") {
        s.insert(0, '\\');
    }
    s = s.replace('[', "\\[").replace(']', "\\]");
    if s.starts_with('>') {
        s.insert(0, '\\');
    }
    s = s.replace('_', "\\_");
    let digits = s.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && s[digits..].starts_with(". ") {
        s.insert(digits, '\\');
    }
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c == '<' && tag_like(&chars[i + 1..]) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `/<(?=\/?[A-Za-z][A-Za-z0-9-]*(?:\s|\/?>))/` after the `<`.
fn tag_like(rest: &[char]) -> bool {
    let mut i = usize::from(rest.first() == Some(&'/'));
    if !rest.get(i).is_some_and(char::is_ascii_alphabetic) {
        return false;
    }
    i += 1;
    while rest
        .get(i)
        .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '-')
    {
        i += 1;
    }
    match rest.get(i) {
        Some(&c) if js::is_space(c) || c == '>' => true,
        Some('/') => rest.get(i + 1) == Some(&'>'),
        _ => false,
    }
}

/// edgeWhitespace: (leading, leadingAscii, leadingNonAscii, trailing, trailingNonAscii, trailingAscii).
fn edges(s: &str) -> [String; 6] {
    let chars: Vec<char> = s.chars().collect();
    let ascii = |c: char| matches!(c, ' ' | '\t' | '\r' | '\n');
    let lead_end = chars
        .iter()
        .position(|&c| !js::is_space(c))
        .unwrap_or(chars.len());
    let lead_ascii = chars[..lead_end]
        .iter()
        .position(|&c| !ascii(c))
        .unwrap_or(lead_end);
    let collect = |r: std::ops::Range<usize>| chars[r].iter().collect::<String>();
    if lead_end == chars.len() {
        return [
            collect(0..lead_end),
            collect(0..lead_ascii),
            collect(lead_ascii..lead_end),
            String::new(),
            String::new(),
            String::new(),
        ];
    }
    let trail_start = chars
        .iter()
        .rposition(|&c| !js::is_space(c))
        .map_or(0, |i| i + 1);
    let trail_ascii = chars[trail_start..]
        .iter()
        .rposition(|&c| !ascii(c))
        .map_or(trail_start, |i| trail_start + i + 1);
    [
        collect(0..lead_end),
        collect(0..lead_ascii),
        collect(lead_ascii..lead_end),
        collect(trail_start..chars.len()),
        collect(trail_start..trail_ascii),
        collect(trail_ascii..chars.len()),
    ]
}

fn flanked(d: &Dom, node: usize, left: bool) -> bool {
    let sibling = if left {
        d.prev_sibling(node)
    } else {
        d.next_sibling(node)
    };
    let test = |t: &str| {
        if left {
            t.ends_with(' ')
        } else {
            t.starts_with(' ')
        }
    };
    match sibling {
        Some(s) if d.is_text(s) => test(d.data(s)),
        Some(s) if d.tag(s) == "code" => false,
        Some(s) if !is_block(d, s) => test(&d.text_content(s)),
        _ => false,
    }
}

fn is_blank(d: &Dom, n: usize) -> bool {
    let tag = d.tag(n);
    !VOID.contains(&tag)
        && !MEANINGFUL_WHEN_BLANK.contains(&tag)
        && js::blank(&d.text_content(n))
        && d.descendants(n)
            .iter()
            .all(|&x| !VOID.contains(&d.tag(x)) && !MEANINGFUL_WHEN_BLANK.contains(&d.tag(x)))
}

fn replacement_for(d: &mut Dom, node: usize, parent_code: bool) -> Option<String> {
    let code = d.tag(node) == "code" || parent_code;
    let (mut leading, mut trailing) = (String::new(), String::new());
    if !is_block(d, node) && !code {
        let [l, la, lna, t, tna, ta] = edges(&d.text_content(node));
        leading = if !la.is_empty() && flanked(d, node, true) {
            lna
        } else {
            l
        };
        trailing = if !ta.is_empty() && flanked(d, node, false) {
            tna
        } else {
            t
        };
    }
    let blank = is_blank(d, node);
    let mut content = process(d, node, code)?;
    if !leading.is_empty() || !trailing.is_empty() {
        content = js::trim(&content).to_owned();
    }
    let out = if blank {
        if is_block(d, node) {
            "\n\n".into()
        } else {
            String::new()
        }
    } else {
        rule(d, node, content)?
    };
    Some(format!("{leading}{out}{trailing}"))
}

/// The first rule that takes `node`, in Rules' order: Defuddle's added rules newest first, then
/// Turndown's own, then keep, then the default.
fn rule(d: &mut Dom, node: usize, content: String) -> Option<String> {
    let block = is_block(d, node);
    if d.attr(node, "data-callout").is_some_and(|t| !t.is_empty()) && d.has_class(node, "callout") {
        return callout(d, node);
    }
    Some(match d.tag(node) {
        "pre" => pre(d, node).unwrap_or(content),
        "a" => match d.attr(node, "href").filter(|h| !h.is_empty()) {
            None => content,
            Some(href) => {
                let title = link_title(d.attr(node, "title").unwrap_or_default());
                format!("[{content}]({}{title})", link_destination(href))
            }
        },
        "del" | "s" | "strike" => format!("~~{content}~~"),
        // Defuddle's math rule, for the vouched fraction: its data-latex as block or inline math.
        "math" => {
            let latex = js::trim(d.attr(node, "data-latex").unwrap_or_default()).to_owned();
            let in_table = d.closest(node, |x| d.tag(x) == "table").is_some();
            let only_in_p = d.parent(node).is_some_and(|p| {
                d.tag(p) == "p"
                    && d.element_children(p) == [node]
                    && d.children(p)
                        .into_iter()
                        .all(|c| c == node || (d.is_text(c) && js::trim(d.data(c)).is_empty()))
            });
            if !in_table && (d.attr(node, "display") == Some("block") || only_in_p) {
                format!("\n$$\n{latex}\n$$\n")
            } else {
                let prev = d.prev_sibling(node);
                let next = d.next_sibling(node);
                let prev_char = prev
                    .filter(|&p| d.is_element(p))
                    .and_then(|p| d.text_content(p).chars().last());
                let next_char = next
                    .filter(|&n| d.is_element(n))
                    .and_then(|n| d.text_content(n).chars().next());
                let start = prev.is_none_or(|p| d.is_text(p) && js::trim(d.data(p)).is_empty());
                let end = next.is_none_or(|n| d.is_text(n) && js::trim(d.data(n)).is_empty());
                let spaced = |c: Option<char>, edge: bool| {
                    if !edge && c.is_some_and(|c| !js::is_space(c) && c != '$') {
                        " "
                    } else {
                        ""
                    }
                };
                format!(
                    "{}${latex}${}",
                    spaced(prev_char, start),
                    spaced(next_char, end)
                )
            }
        }
        // Defuddle's figure rule: the first image, then the figcaption's own Markdown.
        "figure" => {
            let Some(&img) = d.select(node, &["img"]).first() else {
                return Some(content);
            };
            // A figure holding paragraphs outside its caption is a content wrapper.
            let wrapper = d.select(node, &["p"]).into_iter().any(|p| {
                d.closest(p, |x| x == node || d.tag(x) == "figcaption")
                    .is_some_and(|x| x == node)
            });
            if wrapper {
                return Some(content);
            }
            let alt = d.attr(img, "alt").unwrap_or_default().to_owned();
            let src = best_image_src(d, img);
            let caption = match d.select(node, &["figcaption"]).first() {
                Some(&cap) => {
                    let kids = d.children(cap);
                    js::trim(&format!(" {}", turndown(d, &kids)?)).to_owned()
                }
                None => String::new(),
            };
            format!("![{alt}]({src})\n\n{caption}\n\n")
        }
        "img" => {
            let alt = d.attr(node, "alt").unwrap_or_default();
            let src = best_image_src(d, node);
            let src = src.as_str();
            let title = d.attr(node, "title").unwrap_or_default();
            let title = if title.is_empty() {
                String::new()
            } else {
                format!(" \"{title}\"")
            };
            if src.is_empty() {
                String::new()
            } else {
                format!("![{alt}]({src}{title})")
            }
        }
        "li" => list_item(d, node, &content),
        "ul" | "ol" => {
            let top = !d
                .parent(node)
                .is_some_and(|p| matches!(d.tag(p), "ul" | "ol"));
            format!("{}{}\n", if top { "\n" } else { "" }, js::trim(&content))
        }
        "table" => table(d, node, content)?,
        "p" => format!("\n\n{content}\n\n"),
        "br" => "  \n".into(),
        h @ ("h1" | "h2" | "h3" | "h4" | "h5" | "h6") => {
            let level: usize = h[1..].parse().ok()?;
            format!("\n\n{} {content}\n\n", "#".repeat(level))
        }
        "blockquote" => {
            let inner = content.trim_matches('\n');
            let quoted: Vec<String> = inner.split('\n').map(|l| format!("> {l}")).collect();
            format!("\n\n{}\n\n", quoted.join("\n"))
        }
        "hr" => "\n\n---\n\n".into(),
        "em" | "i" => wrap(&content, "*"),
        "strong" | "b" => wrap(&content, "**"),
        "code" => inline_code(&content),
        "sup" | "sub" => outer_html(d, node),
        _ if block => format!("\n\n{content}\n\n"),
        _ => content,
    })
}

/// Defuddle's callout rule: `> [!type]fold title`, then the content, converted again without
/// the title, each line quoted.
fn callout(d: &mut Dom, node: usize) -> Option<String> {
    let kind = d.attr(node, "data-callout").unwrap_or_default().to_owned();
    let fold = match d.attr(node, "data-callout-fold") {
        Some(f @ ("-" | "+")) => f.to_owned(),
        _ => String::new(),
    };
    let find = |d: &Dom, class: &str| {
        d.descendants(node)
            .into_iter()
            .find(|&x| d.has_class(x, class))
    };
    let mut title = find(d, "callout-title-inner")
        .map(|t| js::trim(&d.text_content(t)).to_owned())
        .unwrap_or_default();
    if title.is_empty() {
        let mut chars = kind.chars();
        title = match chars.next() {
            Some(c) if (c as u32) < 0x10000 => c.to_uppercase().chain(chars).collect(),
            _ => kind.clone(),
        };
    }
    if let Some(t) = find(d, "callout-title") {
        d.remove(t);
    }
    let kids = d.children(find(d, "callout-content").unwrap_or(node));
    let inner = turndown(d, &kids)?;
    let quoted: Vec<String> = js::trim(&inner)
        .split('\n')
        .map(|l| format!("> {l}"))
        .collect();
    Some(format!(
        "\n\n> [!{kind}]{fold} {title}\n{}\n\n",
        quoted.join("\n")
    ))
}

/// markdown.ts `getBestImageSrc`: the widest `Nw` entry of the srcset, or else the src.
fn best_image_src(d: &Dom, img: usize) -> String {
    let srcset = d.attr(img, "srcset").unwrap_or_default();
    if !srcset.is_empty() {
        let (mut best, mut width) = (String::new(), 0u64);
        let mut parts: Vec<&str> = Vec::new();
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        for token in js::trim(srcset)
            .split(js::is_space)
            .filter(|t| !t.is_empty())
        {
            let bare = token.strip_suffix(',').unwrap_or(token);
            if let Some(n) = bare.strip_suffix('w').filter(|n| digits(n)) {
                let w: u64 = n.parse().unwrap_or(u64::MAX);
                if !parts.is_empty() && w > width {
                    let url = parts.join(" ");
                    let url = url
                        .strip_prefix(',')
                        .map_or(url.as_str(), |u| u.trim_start_matches(js::is_space))
                        .to_owned();
                    if !url.is_empty() {
                        width = w;
                        best = url;
                    }
                }
                parts.clear();
            } else if bare.strip_suffix('x').is_some_and(|n| {
                let mut it = n.splitn(2, '.');
                it.next().is_some_and(digits) && it.next().is_none_or(digits)
            }) {
                parts.clear();
            } else {
                parts.push(token);
            }
        }
        if !best.is_empty() {
            return best;
        }
    }
    d.attr(img, "src").unwrap_or_default().to_owned()
}

fn wrap(content: &str, delimiter: &str) -> String {
    if js::trim(content).is_empty() {
        String::new()
    } else {
        format!("{delimiter}{content}{delimiter}")
    }
}

/// Turndown's `code` rule.
fn inline_code(content: &str) -> String {
    if content.is_empty() {
        return String::new();
    }
    let content = content.replace("\r\n", " ").replace(['\n', '\r'], " ");
    let spaced = content.len() >= 2
        && content.starts_with(' ')
        && content.ends_with(' ')
        && content[1..content.len() - 1].contains(|c| c != ' ');
    let extra = if content.starts_with('`') || content.ends_with('`') || spaced {
        " "
    } else {
        ""
    };
    let mut runs: Vec<usize> = Vec::new();
    let mut n = 0;
    for c in content.chars().chain(std::iter::once('\0')) {
        if c == '`' {
            n += 1;
        } else if n > 0 {
            runs.push(n);
            n = 0;
        }
    }
    let mut delimiter = 1;
    while runs.contains(&delimiter) {
        delimiter += 1;
    }
    let fence = "`".repeat(delimiter);
    format!("{fence}{extra}{content}{extra}{fence}")
}

/// Defuddle's `preformattedCode` rule; `None` without a code element.
fn pre(d: &Dom, node: usize) -> Option<String> {
    let code = *d.select(node, &["code"]).first()?;
    let class_lang = d.attr(code, "class").and_then(|c| {
        let at = c.find("language-")?;
        let word: String = c[at + 9..]
            .chars()
            .take_while(|&ch| js::is_word(ch))
            .collect();
        (!word.is_empty()).then_some(word)
    });
    let language = d
        .attr(code, "data-lang")
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            d.attr(code, "data-language")
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
        })
        .or(class_lang)
        .or_else(|| {
            d.attr(node, "data-language")
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_default();
    let text = d.text_content(code);
    let clean = js::trim(&text);
    let mut size = 3;
    for line in clean.split('\n') {
        let spaces = line.chars().take_while(|&c| c == ' ').count();
        if spaces <= 3 {
            let ticks = line[spaces..].chars().take_while(|&c| c == '`').count();
            if ticks >= 3 {
                size = size.max(ticks + 1);
            }
        }
    }
    let fence = "`".repeat(size);
    Some(format!("\n{fence}{language}\n{clean}\n{fence}\n"))
}

/// formatMarkdownLinkDestination.
fn link_destination(href: &str) -> String {
    if !href.chars().any(js::is_space) {
        return href.replace('(', "\\(").replace(')', "\\)");
    }
    format!("<{}>", href.replace('>', "\\>"))
}

/// formatMarkdownLinkTitle.
fn link_title(title: &str) -> String {
    if title.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    let mut chars = title.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\n' {
            while chars.peek().is_some_and(|&n| js::is_space(n)) {
                chars.next();
            }
            out.push('\n');
        } else {
            out.push(c);
        }
    }
    format!(" \"{}\"", out.replace('"', "\\\""))
}

/// Defuddle's `listItem` rule, with tab indentation.
fn list_item(d: &Dom, node: usize, content: &str) -> String {
    let lines: Vec<&str> = content
        .trim_end_matches('\n')
        .split('\n')
        .filter(|l| !l.is_empty())
        .collect();
    let content = lines.join("\n\t");
    let mut level = 0;
    let mut up = d.parent(node);
    while let Some(p) = up {
        match d.tag(p) {
            "ul" | "ol" => level += 1,
            "li" => {}
            _ => break,
        }
        up = d.parent(p);
    }
    let parent = d.parent(node);
    let mut prefix = format!("{}- ", "\t".repeat(level.max(1) - 1));
    if let Some(p) = parent.filter(|&p| d.tag(p) == "ol") {
        let index = d
            .element_children(p)
            .iter()
            .position(|&c| c == node)
            .map_or(1, |i| i + 1);
        let number = match d.attr(p, "start").filter(|s| !s.is_empty()) {
            Some(s) => s.parse::<u64>().unwrap_or(0) + index as u64 - 1,
            None => index as u64,
        };
        prefix = format!("{}{number}. ", "\t".repeat(level - 1));
    }
    let tail = if d.next_sibling(node).is_some() {
        "\n"
    } else {
        ""
    };
    format!("{prefix}{}{tail}", js::trim(&content))
}

/// Defuddle's `table` rule for the tables vouch.rs lets through; `None` for a nested one.
fn table(d: &mut Dom, node: usize, content: String) -> Option<String> {
    if d.select(node, &["table"]).iter().any(|&t| t != node) {
        return None;
    }
    let cells: Vec<usize> = d
        .select(node, &["td", "th"])
        .into_iter()
        .filter(|&c| direct_table_child(d, c, node))
        .collect();
    let rows: Vec<usize> = d.select(node, &["tr"]);
    if cells.len() <= 1 {
        let counts: Vec<usize> = rows
            .iter()
            .filter(|&&r| direct_table_child(d, r, node))
            .map(|&r| cells.iter().filter(|&&c| d.parent(c) == Some(r)).count())
            .collect();
        let single = !counts.is_empty() && counts.iter().all(|&c| c == counts[0]) && counts[0] <= 1;
        if single {
            let mut inner = Vec::new();
            for &c in &cells {
                inner.extend(d.children(c));
            }
            return Some(format!("\n\n{}\n\n", turndown(d, &inner)?));
        }
    }
    if cells
        .iter()
        .any(|&c| d.attr(c, "colspan").is_some() || d.attr(c, "rowspan").is_some())
    {
        return None;
    }
    let mut table_rows: Vec<Vec<String>> = Vec::new();
    for r in rows {
        let mut row = Vec::new();
        for c in d.select(r, &["td", "th"]) {
            let children = d.children(c);
            let md = turndown(d, &children)?.replace('\n', " ");
            row.push(js::trim(&md).replace('|', "\\|"));
        }
        table_rows.push(row);
    }
    if table_rows.is_empty() {
        return Some(content);
    }
    let columns = table_rows.iter().map(Vec::len).max().unwrap_or(0);
    if columns == 0 {
        return Some(content);
    }
    let format_row = |cells: &[String]| {
        let mut padded = cells.to_vec();
        padded.resize(columns.max(cells.len()), String::new());
        format!("| {} |", padded.join(" | "))
    };
    let mut lines = vec![format_row(&table_rows[0])];
    lines.push(format!("| {} |", vec!["---"; columns].join(" | ")));
    lines.extend(table_rows[1..].iter().map(|r| format_row(r)));
    Some(format!("\n\n{}\n\n", lines.join("\n")))
}

/// domino's `outerHTML`.
fn outer_html(d: &Dom, node: usize) -> String {
    if d.is_text(node) {
        return d
            .data(node)
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('\u{a0}', "&nbsp;");
    }
    let tag = d.tag(node);
    let mut out = format!("<{tag}");
    for (n, v) in d.attrs(node) {
        let v = v
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('\u{a0}', "&nbsp;");
        out.push_str(&format!(" {n}=\"{v}\""));
    }
    out.push('>');
    if VOID.contains(&tag) {
        return out;
    }
    for c in d.children(node) {
        out.push_str(&outer_html(d, c));
    }
    out.push_str(&format!("</{tag}>"));
    out
}
