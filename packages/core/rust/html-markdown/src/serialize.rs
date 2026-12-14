//! linkedom's `toString` (`outerHTML`) of an element: text escaped as its text-escaper does
//! (`&`, `<`, `>` and no-break space), attribute values with only `"` escaped, void elements
//! with no end tag, and the text of script, style and title as it is.

use crate::dom::Dom;

/// linkedom's text/html `voidElements`.
const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "keygen", "link", "menuitem",
    "meta", "param", "source", "track", "wbr",
];

/// linkedom's `emptyAttributes`: written bare when empty.
const EMPTY: &[&str] = &[
    "allowfullscreen",
    "allowpaymentrequest",
    "async",
    "autofocus",
    "autoplay",
    "checked",
    "class",
    "contenteditable",
    "controls",
    "default",
    "defer",
    "disabled",
    "draggable",
    "formnovalidate",
    "hidden",
    "id",
    "ismap",
    "itemscope",
    "loop",
    "multiple",
    "muted",
    "nomodule",
    "novalidate",
    "open",
    "playsinline",
    "readonly",
    "required",
    "reversed",
    "selected",
    "style",
    "truespeed",
];

/// Elements whose text linkedom writes unescaped.
const RAW: &[&str] = &["script", "style", "title", "textarea", "xmp"];

/// `el.outerHTML`; `None` inside svg or math, whose elements linkedom writes as XML.
pub fn outer_html(d: &Dom, el: usize) -> Option<String> {
    let mut out = String::new();
    write(d, el, &mut out)?;
    Some(out)
}

/// `el.innerHTML`.
pub fn inner_html(d: &Dom, el: usize) -> Option<String> {
    let mut out = String::new();
    for c in d.children(el) {
        write(d, c, &mut out)?;
    }
    Some(out)
}

pub fn escape_text(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\u{a0}' => out.push_str("&#160;"),
            _ => out.push(c),
        }
    }
}

fn write(d: &Dom, node: usize, out: &mut String) -> Option<()> {
    if d.is_text(node) {
        let raw = d.parent(node).is_some_and(|p| RAW.contains(&d.tag(p)));
        if raw {
            out.push_str(d.data(node));
        } else {
            escape_text(d.data(node), out);
        }
        return Some(());
    }
    let tag = d.tag(node);
    // linkedom writes math and svg as XML: the vouched fraction (every element with children,
    // nothing to escape) reads the same either way.
    if tag == "svg" || (tag == "math" && !crate::math::is_frac_element(d, node)) {
        return None;
    }
    out.push('<');
    out.push_str(tag);
    for (name, value) in d.attrs(node) {
        if value.is_empty() && EMPTY.contains(&name.as_str()) {
            // ` id`, ` class` and ` style` are dropped altogether.
            if !matches!(name.as_str(), "id" | "class" | "style") {
                out.push(' ');
                out.push_str(name);
            }
            continue;
        }
        out.push(' ');
        out.push_str(name);
        out.push_str("=\"");
        out.push_str(&value.replace('"', "&quot;"));
        out.push('"');
    }
    out.push('>');
    if VOID.contains(&tag) {
        return Some(());
    }
    for c in d.children(node) {
        write(d, c, out)?;
    }
    out.push_str("</");
    out.push_str(tag);
    out.push('>');
    Some(())
}
