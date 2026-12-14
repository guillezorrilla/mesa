//! linkedom's `toString` (`outerHTML`) of an element: text escaped as its text-escaper does
//! (`&`, `<`, `>` and no-break space), attribute values with only `"` escaped, void elements
//! with no end tag, SVG elements with no children closed with ` />`, and the text of script, style
//! and title as it is.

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

/// `el.outerHTML`.
pub fn outer_html(d: &Dom, el: usize) -> String {
    let mut out = String::new();
    write(d, el, &mut out);
    out
}

/// `el.innerHTML`.
pub fn inner_html(d: &Dom, el: usize) -> String {
    let mut out = String::new();
    for c in d.children(el) {
        write(d, c, &mut out);
    }
    out
}

/// linkedom's SVGElement: svg and every element inside it.
pub fn in_svg(d: &Dom, el: usize) -> bool {
    d.closest(el, |x| d.tag(x) == "svg").is_some()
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

fn write(d: &Dom, node: usize, out: &mut String) {
    if d.is_text(node) {
        let raw = d.parent(node).is_some_and(|p| RAW.contains(&d.tag(p)));
        if raw {
            out.push_str(d.data(node));
        } else {
            escape_text(d.data(node), out);
        }
        return;
    }
    let tag = d.tag(node);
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
    // An SVG element with no children closes itself.
    if d.first_child(node).is_none() && in_svg(d, node) {
        out.push_str(" />");
        return;
    }
    out.push('>');
    if VOID.contains(&tag) {
        return;
    }
    for c in d.children(node) {
        write(d, c, out);
    }
    out.push_str("</");
    out.push_str(tag);
    out.push('>');
}
