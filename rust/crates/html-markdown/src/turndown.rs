//! Turndown 7.2.4 with Defuddle's options and rules (markdown.ts `createMarkdownContent`) over the
//! tree Defuddle hands it, as domino reparses its HTML: whitespace collapsed, each node replaced by
//! the first rule that takes it, then Defuddle's clean-up of the Markdown. shortcut: arXiv's
//! enumerate rule is left out; its lists read as plain lists.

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
pub fn turndown(d: &mut Dom, nodes: &[usize]) -> String {
    if nodes.is_empty() {
        return String::new();
    }
    let root = d.element("x-turndown");
    for &n in nodes {
        let copy = d.clone_node(n);
        d.append(root, copy);
    }
    collapse_whitespace(d, root);
    let output = process(d, root, false);
    // postProcess: referenceLink's append (nothing), then the edges trimmed.
    let output = join(&output, "");
    let output = output.trim_start_matches(['\t', '\r', '\n']);
    output
        .trim_end_matches(|c| matches!(c, '\t' | '\r' | '\n') || js::is_space(c))
        .to_owned()
}

/// `turndownService.turndown` of an element's own HTML, the element included.
fn turndown_self(d: &mut Dom, node: usize) -> String {
    turndown(d, &[node])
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

fn process(d: &mut Dom, parent: usize, parent_code: bool) -> String {
    let mut output = String::new();
    for node in d.children(parent) {
        let replacement = if d.is_text(node) {
            if parent_code {
                d.data(node).to_owned()
            } else {
                escape(d.data(node))
            }
        } else {
            replacement_for(d, node, parent_code)
        };
        output = join(&output, &replacement);
    }
    output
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

fn replacement_for(d: &mut Dom, node: usize, parent_code: bool) -> String {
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
    let mut content = process(d, node, code);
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
        rule(d, node, content)
    };
    format!("{leading}{out}{trailing}")
}

/// The first rule that takes `node`, in Rules' order: Defuddle's added rules newest first, then
/// Turndown's own, then keep, then remove, then the default.
fn rule(d: &mut Dom, node: usize, content: String) -> String {
    let block = is_block(d, node);
    let tag = d.tag(node).to_owned();
    if d.attr(node, "data-callout").is_some_and(|t| !t.is_empty()) && d.has_class(node, "callout") {
        return callout(d, node);
    }
    if d.has_class(node, "math") || d.has_class(node, "katex") {
        return katex(d, node);
    }
    if tag == "math"
        || [
            "mwe-math-element",
            "mwe-math-fallback-image-inline",
            "mwe-math-fallback-image-display",
        ]
        .iter()
        .any(|c| d.has_class(node, c))
    {
        return math(d, node);
    }
    if tag == "pre" {
        return pre(d, node).unwrap_or(content);
    }
    // removals: Defuddle's footnote backlinks.
    if d.attr(node, "href").is_some_and(|h| h.contains("#fnref"))
        || d.has_class(node, "footnote-backref")
    {
        return String::new();
    }
    if tag == "ol"
        && d.parent(node)
            .is_some_and(|p| d.attr(p, "id") == Some("footnotes"))
    {
        return footnotes_list(d, node);
    }
    if tag == "sup"
        && let Some(id) = d.attr(node, "id").and_then(|i| i.strip_prefix("fnref:"))
    {
        return format!("[^{}]", id.split('-').next().unwrap_or_default());
    }
    if tag == "a"
        && d.children(node).len() > 1
        && d.children(node)
            .iter()
            .any(|&c| HEADINGS.contains(&d.tag(c)))
    {
        return complex_link(d, node);
    }
    if let Some(embed) = embed(d, node, &content) {
        return embed;
    }
    match tag.as_str() {
        "a" => match d.attr(node, "href").filter(|h| !h.is_empty()) {
            None => content,
            Some(href) => {
                let title = link_title(d.attr(node, "title").unwrap_or_default());
                format!("[{content}]({}{title})", link_destination(href))
            }
        },
        "del" | "s" | "strike" => format!("~~{content}~~"),
        "mark" => format!("=={content}=="),
        // Defuddle's figure rule: the first image, then the figcaption's own Markdown.
        "figure" => {
            let Some(&img) = d.select(node, &["img"]).first() else {
                return content;
            };
            // A figure holding paragraphs outside its caption is a content wrapper.
            let wrapper = d.select(node, &["p"]).into_iter().any(|p| {
                d.closest(p, |x| x == node || d.tag(x) == "figcaption")
                    .is_some_and(|x| x == node)
            });
            if wrapper {
                return content;
            }
            let alt = d.attr(img, "alt").unwrap_or_default().to_owned();
            let src = best_image_src(d, img);
            let caption = match d.select(node, &["figcaption"]).first() {
                Some(&cap) => {
                    let tag_text = d
                        .descendants(cap)
                        .into_iter()
                        .find(|&x| d.has_class(x, "ltx_tag_figure"))
                        .map(|t| js::trim(&d.text_content(t)).to_owned())
                        .unwrap_or_default();
                    // Math in the caption reads as inline LaTeX.
                    for m in d.select(cap, &["math"]) {
                        let latex = crate::math::extract_latex(d, m);
                        let t = d.text(&format!("${latex}$"));
                        d.replace_with(m, &[t]);
                    }
                    let md = turndown_self(d, cap);
                    js::trim(&format!("{tag_text} {md}")).to_owned()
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
        "button" => content,
        "table" => table(d, node, content),
        "p" => format!("\n\n{content}\n\n"),
        "br" => "  \n".into(),
        h @ ("h1" | "h2" | "h3" | "h4" | "h5" | "h6") => {
            let level: usize = h[1..].parse().unwrap_or(1);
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
        // keep: written as their HTML.
        "iframe" | "video" | "audio" | "sup" | "sub" | "svg" => {
            let html = outer_html(d, node);
            if block {
                format!("\n\n{html}\n\n")
            } else {
                html
            }
        }
        "style" | "script" => String::new(),
        _ if block => format!("\n\n{content}\n\n"),
        _ => content,
    }
}

const HEADINGS: &[&str] = &["h1", "h2", "h3", "h4", "h5", "h6"];

/// Defuddle's math rule: the element's LaTeX as block or inline math.
fn math(d: &Dom, node: usize) -> String {
    let latex = js::trim(&crate::math::extract_latex(d, node)).to_owned();
    let in_table = d.closest(node, |x| d.tag(x) == "table").is_some();
    // isOnlyMathInParagraph.
    let only_in_p = d.parent(node).is_some_and(|p| {
        d.tag(p) == "p"
            && d.element_children(p) == [node]
            && d.children(p)
                .into_iter()
                .all(|c| c == node || (d.is_text(c) && js::trim(d.data(c)).is_empty()))
    });
    let mwe_block = d.parent(node).is_some_and(|p| {
        d.has_class(p, "mwe-math-element")
            && d.prev_sibling(p)
                .is_some_and(|s| d.is_element(s) && d.tag(s) == "p")
    });
    if !in_table
        && (d.attr(node, "display") == Some("block")
            || d.has_class(node, "mwe-math-fallback-image-display")
            || only_in_p
            || mwe_block)
    {
        return format!("\n$$\n{}\n$$\n", block_latex(&latex));
    }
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

/// formatBlockLatex. shortcut: the latex as it is; Defuddle also rewraps some environments.
fn block_latex(latex: &str) -> String {
    latex.to_owned()
}

/// Defuddle's katex rule: data-latex, the KaTeX annotation, or the text.
fn katex(d: &Dom, node: usize) -> String {
    let mut latex = d.attr(node, "data-latex").unwrap_or_default().to_owned();
    if latex.is_empty() {
        latex = d
            .descendants(node)
            .into_iter()
            .find(|&x| {
                d.tag(x) == "annotation"
                    && d.attr(x, "encoding") == Some("application/x-tex")
                    && d.closest(x, |k| d.has_class(k, "katex-mathml"))
                        .is_some_and(|k| d.contains(node, k) && k != node)
            })
            .map(|a| d.text_content(a))
            .unwrap_or_default();
    }
    if latex.is_empty() {
        latex = js::trim(&d.text_content(node)).to_owned();
    }
    let math = d.descendants(node).into_iter().find(|&x| {
        d.tag(x) == "math"
            && d.closest(x, |k| d.has_class(k, "katex-mathml"))
                .is_some_and(|k| d.contains(node, k) && k != node)
    });
    let inline = d.has_class(node, "math-inline")
        || math.is_some_and(|m| d.attr(m, "display") != Some("block"));
    if inline {
        format!("${latex}$")
    } else {
        format!("\n$$\n{latex}\n$$\n")
    }
}

/// Defuddle's footnotesList rule: `[^id]: text` for each item.
fn footnotes_list(d: &mut Dom, node: usize) -> String {
    let mut refs = Vec::new();
    for li in d.element_children(node) {
        let id = d.attr(li, "id").map(|i| match i.strip_prefix("fn:") {
            Some(rest) => rest.to_owned(),
            None => {
                let last = i.rsplit('/').next().unwrap_or_default();
                match last.find("cite_note-") {
                    Some(at) if at + 10 < last.len() => last[at + 10..].to_owned(),
                    _ => i.to_owned(),
                }
            }
        });
        if let Some(&sup) = d.select(li, &["sup"]).first()
            && id.as_deref() == Some(js::trim(&d.text_content(sup)))
        {
            d.remove(sup);
        }
        let kids = d.children(li);
        let md = turndown(d, &kids);
        let md = md.trim_end_matches(js::is_space);
        let md = md
            .strip_suffix("\u{21a9}\u{fe0e}")
            .map_or(md, |m| m.trim_end_matches(js::is_space));
        let id = id
            .map(|i| i.to_lowercase())
            .unwrap_or_else(|| "undefined".into());
        refs.push(format!("[^{id}]: {}", js::trim(md)));
    }
    format!("\n\n{}\n\n", refs.join("\n\n"))
}

/// Defuddle's complexLinkStructure rule: the heading, the rest, then a link to the original.
fn complex_link(d: &mut Dom, node: usize) -> String {
    let href = d.attr(node, "href").map(str::to_owned);
    let title = d.attr(node, "title").unwrap_or_default().to_owned();
    let heading = d
        .descendants(node)
        .into_iter()
        .find(|&x| HEADINGS.contains(&d.tag(x)));
    let heading_md = match heading {
        Some(h) => {
            let md = turndown_self(d, h);
            d.remove(h);
            md
        }
        None => String::new(),
    };
    let kids = d.children(node);
    let rest = turndown(d, &kids);
    let mut md = format!("{heading_md}\n\n{rest}\n\n");
    if let Some(href) = href.filter(|h| !h.is_empty()) {
        md.push_str(&format!(
            "[View original]({}{})",
            link_destination(&href),
            link_title(&title)
        ));
    }
    md
}

/// Defuddle's embedToMarkdown rule: YouTube and X embeds as Obsidian embeds.
fn embed(d: &Dom, node: usize, content: &str) -> Option<String> {
    let src = d.attr(node, "src").filter(|s| !s.is_empty())?;
    let yt = ["youtube.com", "youtube-nocookie.com", "youtu.be"]
        .iter()
        .any(|h| src.contains(h));
    let tw = ["twitter.com", "x.com"].iter().any(|h| src.contains(h));
    if !yt && !tw {
        return None;
    }
    if yt {
        for host in ["youtube.com/", "youtube-nocookie.com/", "youtu.be/"] {
            if let Some(at) = src.find(host) {
                let mut rest = &src[at + host.len()..];
                rest = rest
                    .strip_prefix("embed/")
                    .or_else(|| rest.strip_prefix("watch?v="))
                    .unwrap_or(rest);
                let id: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                    .collect();
                if !id.is_empty() {
                    return Some(format!("\n![](https://www.youtube.com/watch?v={id})\n"));
                }
            }
        }
    }
    for host in ["twitter.com/", "x.com/"] {
        if let Some(at) = src.find(host) {
            let parts: Vec<&str> = src[at + host.len()..].splitn(4, '/').collect();
            if parts.len() >= 3 && parts[1] == "status" && !parts[0].is_empty() {
                let id: String = parts[2].chars().take_while(char::is_ascii_digit).collect();
                if !id.is_empty() {
                    return Some(format!("\n![](https://x.com/{}/status/{id})\n", parts[0]));
                }
            }
        }
    }
    if let Some(at) = src.find("twitter.com/embed/Tweet.html?")
        && let Some(i) = src[at..].find("id=")
    {
        let id: String = src[at + i + 3..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if !id.is_empty() {
            return Some(format!("\n![](https://x.com/i/status/{id})\n"));
        }
    }
    Some(content.to_owned())
}

/// Defuddle's callout rule: `> [!type]fold title`, then the content, converted again without
/// the title, each line quoted.
fn callout(d: &mut Dom, node: usize) -> String {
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
    let inner = turndown(d, &kids);
    let quoted: Vec<String> = js::trim(&inner)
        .split('\n')
        .map(|l| format!("> {l}"))
        .collect();
    format!("\n\n> [!{kind}]{fold} {title}\n{}\n\n", quoted.join("\n"))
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
    let checkbox = d
        .select(node, &["input"])
        .into_iter()
        .find(|&i| d.attr(i, "type") == Some("checkbox"));
    let task = match checkbox {
        Some(c) if d.has_class(node, "task-list-item") => {
            if d.attr(c, "checked").is_some_and(|v| !v.is_empty()) {
                "[x] "
            } else {
                "[ ] "
            }
        }
        _ => "",
    };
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
    format!("{prefix}{task}{}{tail}", js::trim(&content))
}

/// Defuddle's `table` rule.
fn table(d: &mut Dom, node: usize, content: String) -> String {
    if ["ltx_equation", "ltx_eqn_table", "numblk"]
        .iter()
        .any(|c| d.has_class(node, c))
    {
        return nested_equations(d, node);
    }
    let nested = d.select(node, &["table"]).iter().any(|&t| t != node);
    let cells: Vec<usize> = d
        .select(node, &["td", "th"])
        .into_iter()
        .filter(|&c| direct_table_child(d, c, node))
        .collect();
    if nested || cells.len() <= 1 {
        let counts: Vec<usize> = d
            .select(node, &["tr"])
            .into_iter()
            .filter(|&r| direct_table_child(d, r, node))
            .map(|r| cells.iter().filter(|&&c| d.parent(c) == Some(r)).count())
            .collect();
        let single = !counts.is_empty() && counts.iter().all(|&c| c == counts[0]) && counts[0] <= 1;
        if single || nested {
            let mut inner = Vec::new();
            for &c in &cells {
                inner.extend(d.children(c));
            }
            return format!("\n\n{}\n\n", turndown(d, &inner));
        }
    }
    let all_cells = d.select(node, &["td", "th"]);
    if all_cells
        .iter()
        .any(|&c| d.attr(c, "colspan").is_some() || d.attr(c, "rowspan").is_some())
    {
        return format!("\n\n{}\n\n", cleanup_table_html(d, node));
    }
    let rows: Vec<usize> = d
        .select(node, &["tr"])
        .into_iter()
        .filter(|&r| direct_table_child(d, r, node))
        .collect();
    let mut table_rows: Vec<Vec<String>> = Vec::new();
    for r in rows {
        let mut row = Vec::new();
        for c in d.element_children(r) {
            if !matches!(d.tag(c), "td" | "th") {
                continue;
            }
            let children = d.children(c);
            let md = turndown(d, &children).replace('\n', " ");
            row.push(js::trim(&md).replace('|', "\\|"));
        }
        table_rows.push(row);
    }
    if table_rows.is_empty() {
        return content;
    }
    let columns = table_rows.iter().map(Vec::len).max().unwrap_or(0);
    if columns == 0 {
        return content;
    }
    let format_row = |cells: &[String]| {
        let mut padded = cells.to_vec();
        padded.resize(columns.max(cells.len()), String::new());
        format!("| {} |", padded.join(" | "))
    };
    let mut lines = vec![format_row(&table_rows[0])];
    lines.push(format!("| {} |", vec!["---"; columns].join(" | ")));
    lines.extend(table_rows[1..].iter().map(|r| format_row(r)));
    format!("\n\n{}\n\n", lines.join("\n"))
}

/// handleNestedEquations: each math element's LaTeX, inline or block.
fn nested_equations(d: &Dom, node: usize) -> String {
    let parts: Vec<String> = d
        .select(node, &["math"])
        .into_iter()
        .map(|m| {
            let latex = d
                .descendants(m)
                .into_iter()
                .find(|&a| {
                    d.tag(a) == "annotation" && d.attr(a, "encoding") == Some("application/x-tex")
                })
                .map(|a| js::trim(&d.text_content(a)).to_owned())
                .filter(|l| !l.is_empty())
                .or_else(|| d.attr(m, "alttext").map(|a| js::trim(a).to_owned()));
            match latex.filter(|l| !l.is_empty()) {
                None => String::new(),
                Some(l) => {
                    let inline = d
                        .closest(m, |x| {
                            d.has_class(x, "ltx_eqn_inline")
                                || d.has_class(x, "mwe-math-element-inline")
                        })
                        .is_some();
                    if inline {
                        format!("${l}$")
                    } else {
                        format!("\n$$\n{l}\n$$")
                    }
                }
            }
        })
        .collect();
    parts.join("\n\n")
}

/// cleanupTableHTML: the table's HTML with only layout attributes, its entities for `&`, `<` and
/// `>` decoded.
fn cleanup_table_html(d: &mut Dom, node: usize) -> String {
    const KEEP: &[&str] = &[
        "src", "href", "style", "align", "width", "height", "rowspan", "colspan", "bgcolor",
        "scope", "valign", "headers",
    ];
    let copy = d.clone_node(node);
    let mut all = vec![copy];
    all.extend(d.descendants(copy));
    for el in all {
        for (n, _) in d.attrs(el).to_vec() {
            if !KEEP.contains(&n.as_str()) {
                d.remove_attr(el, &n);
            }
        }
    }
    outer_html(d, copy)
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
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
