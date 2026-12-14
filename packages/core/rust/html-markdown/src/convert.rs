//! html-markdown.ts `htmlToMarkdown`: `html` as Markdown, all of it, its relative links made
//! absolute against `url`, through linkedom, Defuddle 0.19.4 (FAITHFUL) and Turndown. `Err` names
//! why this port does not vouch for the HTML (vouch.rs); the original converts it.

use crate::dom::{BODY, Dom};
use crate::js;

pub fn html_to_markdown(html: &str, url: &str) -> Result<String, &'static str> {
    if js::trim(html).is_empty() {
        return Ok(String::new());
    }
    crate::vouch::extractor_free(url)?;
    unclaimed(html, url)
}

/// `html_to_markdown` for a page URL the caller has settled no site extractor claims (the
/// Defuddle port's extractor registry, for a web page's second pass).
pub fn unclaimed(html: &str, url: &str) -> Result<String, &'static str> {
    if js::trim(html).is_empty() {
        return Ok(String::new());
    }
    // Line terminators JavaScript's `^` and `.` read apart from \n.
    if html.contains(['\u{2028}', '\u{2029}']) {
        return Err(
            "a line or paragraph separator, which JavaScript's regular expressions read as a line end",
        );
    }
    let base = crate::url::Base::parse(url).ok_or("a page URL the URL subset cannot read")?;
    let mut d = crate::parse::parse(html).ok_or(
        "markup linkedom's parse was not ported for (a tag, attribute name, entity or character)",
    )?;
    let title = crate::vouch::input(&d, &base)?;
    keep_task_boxes(&mut d);
    // Defuddle's clone, normalized.
    d.normalize(BODY);
    crate::standardize::standardize(&mut d, BODY, &title);
    resolve_urls(&mut d, &base).ok_or("an href or src the URL subset cannot resolve")?;
    // Its HTML, reparsed, holds adjacent text as one node.
    d.normalize(BODY);
    crate::vouch::stable(&d)?;
    let children = d.children(BODY);
    let markdown =
        crate::turndown::turndown(&mut d, &children).ok_or("a nested table or a spanning cell")?;
    Ok(task_boxes(js::trim(&clean(&markdown))))
}

/// markdown.ts `createMarkdownContent` of Defuddle's content, then htmlToMarkdown's task boxes:
/// the tree Turndown's domino parse builds from it, when that is the tree linkedom's gives and
/// every element one the converter's rules are ported for.
pub fn content_markdown(content: &str) -> Result<String, &'static str> {
    if content.contains(['\u{2028}', '\u{2029}']) {
        return Err(
            "a line or paragraph separator, which JavaScript's regular expressions read as a line end",
        );
    }
    if content.to_ascii_lowercase().contains("<wbr") {
        return Err("a wbr tag, which the converter strips from the HTML");
    }
    let page = format!("<!doctype html><html><head></head><body>{content}</body></html>");
    let mut d =
        crate::parse::parse_document(&page).ok_or("content linkedom's parse was not ported for")?;
    d.normalize(BODY);
    for el in d.descendants(BODY) {
        if !crate::parse::vouched_tag(d.tag(el)) && d.tag(el) != "picture" {
            return Err("an element the converter's ported rules do not cover");
        }
        if d.tag(el) == "math" && !crate::math::is_frac_element(&d, el) {
            return Err("math other than the vouched fraction");
        }
    }
    crate::vouch::stable(&d)?;
    let children = d.children(BODY);
    let markdown =
        crate::turndown::turndown(&mut d, &children).ok_or("a nested table or a spanning cell")?;
    Ok(task_boxes(js::trim(&clean(&markdown))))
}

/// keepTaskBoxes: Atlassian's task items and HTML checkboxes as `[x] ` and `[ ] `.
fn keep_task_boxes(d: &mut Dom) {
    for li in d.select(BODY, &["li"]) {
        if d.attr(li, "data-inline-task-id").is_some() {
            let mark = if d.has_class(li, "checked") {
                "[x] "
            } else {
                "[ ] "
            };
            let t = d.text(mark);
            let first = d.first_child(li);
            d.insert_before(li, t, first);
        }
    }
    for input in d.select(BODY, &["input"]) {
        if d.attr(input, "type") == Some("checkbox") {
            let mark = if d.attr(input, "checked").is_some() {
                "[x] "
            } else {
                "[ ] "
            };
            let t = d.text(mark);
            d.replace_with(input, &[t]);
        }
    }
}

/// resolveRelativeUrls over `[href]` and `[src]`.
fn resolve_urls(d: &mut Dom, base: &crate::url::Base) -> Option<()> {
    for el in d.descendants(BODY) {
        for name in ["href", "src"] {
            if let Some(v) = d
                .attr(el, name)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
            {
                let resolved = base.resolve(&v)?;
                d.set_attr(el, name, &resolved);
            }
        }
    }
    Some(())
}

/// createMarkdownContent's clean-up of Turndown's Markdown.
fn clean(markdown: &str) -> String {
    let mut md = markdown.to_owned();
    // A leading `# title` line goes.
    if let Some(rest) = md.strip_prefix("# ") {
        let line = rest.find(['\n', '\r']).unwrap_or(rest.len());
        if line > 0 && rest[line..].starts_with('\n') {
            let after = rest[line..].trim_start_matches('\n');
            md = after.to_owned();
        }
    }
    md = empty_links(&md);
    md = bang_space(&md);
    let mut collapsed = String::new();
    let mut run = 0;
    for c in md.chars() {
        if c == '\n' {
            run += 1;
            if run <= 2 {
                collapsed.push(c);
            }
        } else {
            run = 0;
            collapsed.push(c);
        }
    }
    blank_quote_runs(&collapsed)
}

/// `/\n*(?<!!)\[]\([^)]+\)\n*/g` removed.
fn empty_links(md: &str) -> String {
    let b = md.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    let mut last = 0;
    while i < b.len() {
        if md[i..].starts_with("[](") && (i == 0 || b[i - 1] != b'!') {
            let inner = &md[i + 3..];
            if let Some(close) = inner.find(')').filter(|&c| c > 0) {
                let mut start = i;
                while start > last && b[start - 1] == b'\n' {
                    start -= 1;
                }
                let mut end = i + 3 + close + 1;
                while end < b.len() && b[end] == b'\n' {
                    end += 1;
                }
                out.push_str(&md[last..start]);
                last = end;
                i = end;
                continue;
            }
        }
        i += md[i..].chars().next().map_or(1, char::len_utf8);
    }
    out.push_str(&md[last..]);
    out
}

/// `/!(?=!\[|\[!\[)/g` becomes `! `.
fn bang_space(md: &str) -> String {
    let mut out = String::new();
    for (i, c) in md.char_indices() {
        out.push(c);
        if c == '!' && (md[i + 1..].starts_with("![") || md[i + 1..].starts_with("[![")) {
            out.push(' ');
        }
    }
    out
}

/// BLANK_QUOTE_LINE_RUN: of consecutive lines holding only `>` markers, the first stays.
fn blank_quote_runs(md: &str) -> String {
    let blank = |l: &str| {
        let t = l.trim_start_matches([' ', '\t']);
        t.starts_with('>') && t.chars().all(|c| matches!(c, ' ' | '\t' | '>'))
    };
    let lines: Vec<&str> = md.split('\n').collect();
    let mut out: Vec<&str> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if i > 0 && blank(l) && blank(lines[i - 1]) {
            continue;
        }
        out.push(l);
    }
    out.join("\n")
}

/// htmlToMarkdown's own step: the escaped boxes at an item's start become a task list.
fn task_boxes(md: &str) -> String {
    let lines: Vec<String> = md
        .split('\n')
        .map(|l| {
            let lead = l.len() - l.trim_start_matches(js::is_space).len();
            let rest = &l[lead..];
            for marker in ["- ", "* ", "+ "] {
                for mark in ["\\[ \\] ", "\\[x\\] "] {
                    if let Some(after) =
                        rest.strip_prefix(marker).and_then(|r| r.strip_prefix(mark))
                    {
                        let plain = mark.replace('\\', "");
                        return format!("{}{marker}{plain}{after}", &l[..lead]);
                    }
                }
            }
            l.to_owned()
        })
        .collect();
    js::trim(&lines.join("\n")).to_owned()
}

#[cfg(test)]
mod tests {
    use super::html_to_markdown;

    const PAGE: &str = "https://acme.atlassian.net/wiki/spaces/S/pages/1";

    #[test]
    fn converts_what_it_vouches_for() {
        let md = |html| html_to_markdown(html, PAGE);
        assert_eq!(md("<p>Hi <b>there</b></p>"), Ok("Hi **there**".into()));
        assert_eq!(
            md(r#"<p><a href="/browse/A-2">A-2</a> &amp; <a href="../x y">up</a></p>"#),
            Ok("[A-2](https://acme.atlassian.net/browse/A-2) & [up](https://acme.atlassian.net/wiki/spaces/S/x%20y)".into())
        );
        assert_eq!(
            md(
                r#"<ul class="inline-task-list"><li class="checked" data-inline-task-id="1"><span>Done</span></li><li data-inline-task-id="2">Todo</li></ul>"#
            ),
            Ok("- [x] Done\n- [ ] Todo".into())
        );
        assert_eq!(md(" \n "), Ok(String::new()));
    }

    #[test]
    fn converts_a_figure() {
        let md = |html| html_to_markdown(html, PAGE);
        assert_eq!(
            md(
                r#"<figure><img src="/a.png" srcset="https://acme.atlassian.net/a-1.png 400w, https://acme.atlassian.net/a-2.png 800w" alt="x"> <figcaption>A *copper* lantern</figcaption></figure>"#
            ),
            Ok("![x](https://acme.atlassian.net/a-2.png)\n\nA \\*copper\\* lantern".into())
        );
        assert!(md(r#"<figure><img src="/a.png" alt="a long enough alt"></figure>"#).is_err());
        assert!(md(r#"<p><img src="/a.png" srcset="/a-1.png 400w" alt="x"></p>"#).is_err());
    }

    #[test]
    fn converts_a_vouched_fraction() {
        let md = |html: &str| html_to_markdown(html, PAGE);
        let math = r#"<math data-latex="\frac{a}{b}" display="DISPLAY" xmlns="http://www.w3.org/1998/Math/MathML"><mfrac><mi>a</mi> <mi>b</mi></mfrac></math>"#;
        assert_eq!(
            md(&format!("<p>{}</p>", math.replace("DISPLAY", "block"))),
            Ok("$$\n\\frac{a}{b}\n$$".into())
        );
        assert_eq!(
            md(&format!(
                "<p>Lead {} tail</p>",
                math.replace("DISPLAY", "inline")
            )),
            Ok("Lead $\\frac{a}{b}$ tail".into())
        );
        assert!(md(&format!("<div>{}</div>", math.replace("DISPLAY", "inline"))).is_err());
    }

    #[test]
    fn names_what_it_does_not() {
        assert!(html_to_markdown(r##"<p><a href="#x">x</a></p>"##, PAGE).is_err());
        assert!(html_to_markdown("<p>x</p>", "https://example.com/a").is_err());
    }
}
