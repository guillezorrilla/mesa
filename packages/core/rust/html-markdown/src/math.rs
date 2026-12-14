//! Defuddle 0.19.4's math (elements/math.base.ts and math.full.ts, and markdown.ts' extractLatex):
//! every math shape a page carries (MathML, KaTeX, MathJax, math scripts, LaTeX images, raw
//! `$...$` LaTeX) becomes one clean `<math data-latex display>`, which Turndown writes as `$...$`
//! or `$$...$$`. MathML with no LaTeX beside it is read by a small MathML-to-LaTeX converter.

use crate::css::sel;
use crate::dom::Dom;
use crate::js;

pub const MATHML: &str = "http://www.w3.org/1998/Math/MathML";

/// mathSelectors.
const MATH_SELECTORS: &str = r#"img.latex[src*="latex.php"], span.MathJax, mjx-container, script[type^="math/"], .MathJax_Display, .MathJax_SVG, .MathJax_MathML, .mwe-math-element, .mwe-math-fallback-image-inline, .mwe-math-fallback-image-display, .mwe-math-mathml-inline, .mwe-math-mathml-display, .katex, .katex-display, .katex-mathml, .katex-html, [data-katex], math, [data-math], [data-latex], [data-tex], annotation[encoding="application/x-tex"]"#;

/// mathFastCheck.
const MATH_FAST_CHECK: &str = r#"math, mjx-container, .MathJax, .katex, img.latex, [data-math], [data-latex], script[type^="math/"]"#;

fn class(d: &Dom, el: usize) -> String {
    d.attr(el, "class").unwrap_or_default().to_owned()
}

fn annotation(d: &Dom, el: usize) -> Option<usize> {
    sel!(r#"annotation[encoding="application/x-tex"]"#).first(d, el)
}

/// createCleanMathEl: the math element, its MathML moved in from `mathml` or else its LaTeX as
/// text. shortcut: LaTeX with no MathML stays text where temml would render MathML; Turndown
/// reads the data-latex either way.
pub fn clean_math(d: &mut Dom, mathml: Option<usize>, latex: &str, block: bool) -> usize {
    let math = d.element("math");
    d.set_attr(math, "xmlns", MATHML);
    d.set_attr(math, "display", if block { "block" } else { "inline" });
    d.set_attr(math, "data-latex", latex);
    match mathml {
        Some(m) => {
            let copy = d.clone_node(m);
            flatten_tagged_equation_tables(d, copy);
            for c in d.children(copy) {
                d.append(math, c);
            }
        }
        None if !latex.is_empty() => {
            let t = d.text(latex);
            d.append(math, t);
        }
        None => {}
    }
    math
}

/// flattenTaggedEquationTables: a one-row mtable whose row is an mlabeledtr becomes an mrow of
/// the equation, then its label.
fn flatten_tagged_equation_tables(d: &mut Dom, math: usize) {
    for table in d.select(math, &["mtable"]) {
        let rows: Vec<usize> = d
            .element_children(table)
            .into_iter()
            .filter(|&c| matches!(d.tag(c), "mtr" | "mlabeledtr"))
            .collect();
        let [row] = rows[..] else { continue };
        if d.tag(row) != "mlabeledtr" {
            continue;
        }
        let cells: Vec<usize> = d
            .element_children(row)
            .into_iter()
            .filter(|&c| d.tag(c) == "mtd")
            .collect();
        if cells.len() < 2 {
            continue;
        }
        let mrow = d.element("mrow");
        for &cell in &cells[1..] {
            for c in d.children(cell) {
                d.append(mrow, c);
            }
        }
        if d.first_child(cells[0]).is_some() {
            let spacer = d.element("mspace");
            d.set_attr(spacer, "width", "2em");
            d.append(mrow, spacer);
            for c in d.children(cells[0]) {
                d.append(mrow, c);
            }
        }
        d.replace_with(table, &[mrow]);
    }
}

/// getMathMLFromElement: the math element holding `el`'s MathML.
fn mathml_of(d: &mut Dom, el: usize) -> Option<usize> {
    if d.tag(el) == "math" {
        return Some(el);
    }
    if let Some(s) = d.attr(el, "data-mathml").filter(|s| !s.is_empty()) {
        let frag = crate::parse::parse(s);
        if let Some(m) = sel!("math").first(&frag, crate::dom::BODY) {
            return Some(d.adopt(&frag, m));
        }
    }
    if let Some(c) = sel!(".MJX_Assistive_MathML, mjx-assistive-mml").first(d, el)
        && let Some(m) = sel!("math").first(d, c)
    {
        return Some(m);
    }
    if let Some(m) = sel!(".katex-mathml math").first(d, el) {
        return Some(m);
    }
    let mjx = if d.tag(el) == "mjx-math" {
        Some(el)
    } else {
        sel!("mjx-math").first(d, el)
    };
    mjx.and_then(|m| mathml_from_mjx(d, m))
}

/// reconstructMathMLFromMjx: MathJax's CHTML tree read back as MathML.
fn mathml_from_mjx(d: &mut Dom, mjx: usize) -> Option<usize> {
    let math = d.element("math");
    d.set_attr(math, "xmlns", MATHML);
    for c in d.element_children(mjx) {
        for n in mjx_node(d, c) {
            d.append(math, n);
        }
    }
    d.first_child(math)?;
    if d.attr(mjx, "display") == Some("true") {
        d.set_attr(math, "display", "block");
    }
    Some(math)
}

fn glyphs(s: &str) -> String {
    // shortcut: NFKC folds only the Mathematical Alphanumeric letters here, not every
    // compatibility character.
    s.chars()
        .filter(|c| !matches!(c, '\u{2061}'..='\u{2064}'))
        .map(fold_math_letter)
        .collect()
}

/// NFKC of a Mathematical Alphanumeric Symbol (U+1D400..U+1D6A3): its plain Latin letter.
fn fold_math_letter(c: char) -> char {
    let n = c as u32;
    if (0x1d400..=0x1d6a3).contains(&n) {
        let i = (n - 0x1d400) % 52;
        let base = if i < 26 {
            b'A' as u32 + i
        } else {
            b'a' as u32 + i - 26
        };
        return char::from_u32(base).unwrap_or(c);
    }
    match c {
        '\u{210e}' => 'h',
        _ => c,
    }
}

fn mjx_node(d: &mut Dom, node: usize) -> Vec<usize> {
    let tag = d.tag(node).to_owned();
    if tag == "mjx-c" {
        let t = glyphs(&d.text_content(node));
        return if t.is_empty() {
            vec![]
        } else {
            vec![d.text(&t)]
        };
    }
    if matches!(
        tag.as_str(),
        "mjx-nstrut"
            | "mjx-dstrut"
            | "mjx-strut"
            | "mjx-line"
            | "mjx-spacer"
            | "mjx-break"
            | "mjx-mark"
    ) {
        return vec![];
    }
    let Some(name) = tag.strip_prefix("mjx-") else {
        return vec![];
    };
    let flat = |d: &mut Dom, n: Option<usize>, skip: Option<usize>| -> Vec<usize> {
        let Some(n) = n else { return vec![] };
        let mut out = Vec::new();
        for c in d.element_children(n) {
            if Some(c) != skip {
                out.extend(mjx_node(d, c));
            }
        }
        out
    };
    let wrap = |d: &mut Dom, parts: Vec<usize>| -> usize {
        if let [one] = parts[..] {
            return one;
        }
        let mrow = d.element("mrow");
        for p in parts {
            d.append(mrow, p);
        }
        mrow
    };
    let build = |d: &mut Dom, name: &str, kids: Vec<usize>| -> usize {
        let el = d.element(name);
        for k in kids {
            d.append(el, k);
        }
        el
    };
    let first = |d: &Dom, s: &str| d.descendants(node).into_iter().find(|&x| d.tag(x) == s);
    let direct = |d: &Dom, s: &str| {
        d.element_children(node)
            .into_iter()
            .find(|&x| d.tag(x) == s)
    };
    match name {
        "mi" | "mo" | "mn" | "mtext" | "ms" | "mspace" | "mglyph" => {
            let t = glyphs(&d.text_content(node));
            if t.is_empty() && name != "mspace" {
                return vec![];
            }
            let el = d.element(name);
            if !t.is_empty() {
                let tn = d.text(&t);
                d.append(el, tn);
            }
            vec![el]
        }
        "mrow" | "mstyle" | "mpadded" | "mphantom" | "menclose" | "merror" | "mtable" | "mtr"
        | "mtd" | "mlabeledtr" => {
            let kids = flat(d, Some(node), None);
            vec![build(d, name, kids)]
        }
        "mfrac" => {
            let (n, m) = (first(d, "mjx-num"), first(d, "mjx-den"));
            let num = flat(d, n, None);
            let num = wrap(d, num);
            let den = flat(d, m, None);
            let den = wrap(d, den);
            vec![build(d, "mfrac", vec![num, den])]
        }
        "msqrt" => {
            let b = first(d, "mjx-box").or(Some(node));
            let kids = flat(d, b, None);
            vec![build(d, "msqrt", kids)]
        }
        "msub" | "msup" => {
            let script = direct(d, "mjx-script");
            let base = flat(d, Some(node), script);
            let base = wrap(d, base);
            let sup = flat(d, script, None);
            let sup = wrap(d, sup);
            vec![build(d, name, vec![base, sup])]
        }
        "msubsup" => {
            let script = direct(d, "mjx-script");
            let base = flat(d, Some(node), script);
            let base = wrap(d, base);
            let parts = flat(d, script, None);
            let (sub, sup) = match parts[..] {
                [] => (d.element("mrow"), d.element("mrow")),
                [one] => (one, d.element("mrow")),
                _ => (parts[parts.len() - 1], parts[0]),
            };
            vec![build(d, "msubsup", vec![base, sub, sup])]
        }
        "munder" | "mover" | "munderover" => {
            let b = first(d, "mjx-base");
            let base = flat(d, b, None);
            let base = wrap(d, base);
            let (u, o) = (first(d, "mjx-under"), first(d, "mjx-over"));
            let under = flat(d, u, None);
            let under = wrap(d, under);
            let over = flat(d, o, None);
            let over = wrap(d, over);
            let kids = match name {
                "munder" => vec![base, under],
                "mover" => vec![base, over],
                _ => vec![base, under, over],
            };
            vec![build(d, name, kids)]
        }
        _ => flat(d, Some(node), None),
    }
}

/// getBasicLatexFromElement.
fn basic_latex(d: &Dom, el: usize) -> Option<String> {
    for a in ["data-latex", "data-math"] {
        if let Some(v) = d.attr(el, a).filter(|v| !v.is_empty()) {
            return Some(v.to_owned());
        }
    }
    if let Some(p) = d.parent_element(el)
        && d.has_class(p, "hurmet-tex")
        && let Some(v) = d.attr(p, "data-entry").filter(|v| !v.is_empty())
    {
        return Some(v.to_owned());
    }
    if d.tag(el) == "img" && d.has_class(el, "latex") {
        if let Some(alt) = d.attr(el, "alt").filter(|v| !v.is_empty()) {
            return Some(alt.to_owned());
        }
        if let Some(src) = d.attr(el, "src")
            && let Some(at) = src.find("latex.php?latex=")
        {
            let raw: String = src[at + 16..].chars().take_while(|&c| c != '&').collect();
            if !raw.is_empty() {
                return Some(decode_uri(&raw).replace('+', " "));
            }
        }
    }
    if let Some(a) = annotation(d, el) {
        let t = d.text_content(a);
        if !t.is_empty() {
            return Some(js::trim(&t).to_owned());
        }
    }
    let math_script = |x: usize| {
        d.tag(x) == "script"
            && matches!(
                d.attr(x, "type"),
                Some("math/tex" | "math/tex; mode=display")
            )
    };
    if math_script(el) {
        return Some(js::trim(&d.text_content(el)).to_owned()).filter(|s| !s.is_empty());
    }
    if let Some(p) = d.parent_element(el)
        && let Some(s) = d.descendants(p).into_iter().find(|&x| math_script(x))
    {
        return Some(js::trim(&d.text_content(s)).to_owned()).filter(|s| !s.is_empty());
    }
    if d.tag(el) == "math" {
        let t = js::trim(&d.text_content(el)).to_owned();
        if !t.is_empty() {
            return Some(t);
        }
    }
    d.attr(el, "alt").map(str::to_owned)
}

/// isBlockDisplay.
fn is_block_display(d: &Dom, el: usize) -> bool {
    if d.attr(el, "display") == Some("block") {
        return true;
    }
    let c = class(d, el).to_lowercase();
    if c.contains("display") || c.contains("block") {
        return true;
    }
    if sel!(r#".katex-display, .MathJax_Display, [data-display="block"]"#)
        .closest(d, el)
        .is_some()
    {
        return true;
    }
    if d.prev_element(el).is_some_and(|p| d.tag(p) == "p") {
        return true;
    }
    if d.has_class(el, "mwe-math-fallback-image-display") {
        return true;
    }
    if d.has_class(el, "katex") {
        return sel!(".katex-display").closest(d, el).is_some();
    }
    if let Some(v) = d.attr(el, "display") {
        return v == "true";
    }
    if d.tag(el) == "script" && d.attr(el, "type") == Some("math/tex; mode=display") {
        return true;
    }
    sel!("[display]")
        .closest(d, el)
        .is_some_and(|p| d.attr(p, "display") == Some("true"))
}

/// mathRules on `root`: each math shape replaced by its clean math element.
pub fn math_rules(d: &mut Dom, root: usize) {
    if sel!(MATH_FAST_CHECK).first(d, root).is_none() {
        return;
    }
    for el in sel!(MATH_SELECTORS).all(d, root) {
        // Inside a shape an earlier one replaced.
        if !d.contains(root, el) {
            continue;
        }
        let mathml = mathml_of(d, el);
        let latex = basic_latex(d, el)
            .or_else(|| mathml.map(|m| mathml_to_latex(d, m)))
            .unwrap_or_default();
        let block = is_block_display(d, el);
        let clean = clean_math(d, mathml, &latex, block);
        let math_script =
            d.tag(el) == "script" && d.attr(el, "type").is_some_and(|t| t.starts_with("math/"));
        if !math_script && let Some(p) = d.parent(el) {
            let scripts = sel!(r#"script[type^="math/"], .MathJax_Preview, script[type="text/javascript"][src*="mathjax"], script[type="text/javascript"][src*="katex"]"#).all(d, p);
            for s in scripts {
                if s != el {
                    d.remove(s);
                }
            }
        }
        d.replace_with(el, &[clean]);
    }
}

/// LOOKS_LIKE_LATEX_RE.
pub fn looks_like_latex(s: &str) -> bool {
    let b = s.as_bytes();
    (0..b.len()).any(|i| {
        b[i] == b'\\'
            && b.get(i + 1).is_some_and(u8::is_ascii_alphabetic)
            && b.get(i + 2).is_some_and(u8::is_ascii_alphabetic)
    })
}

/// decodeURIComponent, lenient: a broken escape stays as it is.
fn decode_uri(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let Some(h) = s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(h);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_owned())
}

/// extractLatexFromImageSrc.
pub fn latex_from_image_src(src: &str) -> Option<String> {
    let decode = |raw: &str| {
        let t = decode_uri(&raw.replace('+', " "));
        looks_like_latex(&t).then_some(t)
    };
    let lower = src.to_ascii_lowercase();
    for p in ["latex", "chl", "tex", "eq", "math"] {
        for lead in ['?', '&'] {
            if let Some(at) = lower.find(&format!("{lead}{p}=")) {
                let raw: String = src[at + p.len() + 2..]
                    .chars()
                    .take_while(|&c| c != '&' && c != '#')
                    .collect();
                if !raw.is_empty()
                    && let Some(l) = decode(&raw)
                {
                    return Some(l);
                }
            }
        }
    }
    if let Some(q) = src.find('?') {
        let raw: String = src[q + 1..].chars().take_while(|&c| c != '#').collect();
        if !raw.is_empty()
            && let Some(l) = decode(&raw)
        {
            return Some(l);
        }
    }
    let path = src.split('?').next().unwrap_or_default();
    for seg in path.split('/').rev() {
        if seg.to_ascii_lowercase().contains("%5c")
            && let Some(l) = decode(seg)
        {
            return Some(l);
        }
    }
    None
}

/// convertLatexImages: an image whose src or alt carries LaTeX becomes its math element.
pub fn convert_latex_images(d: &mut Dom, root: usize) {
    for img in sel!("img[src]").all(d, root) {
        let src = d.attr(img, "src").unwrap_or_default().to_owned();
        if src.is_empty() {
            continue;
        }
        let latex = latex_from_image_src(&src).or_else(|| {
            let alt = d.attr(img, "alt").unwrap_or_default();
            looks_like_latex(alt).then(|| alt.to_owned())
        });
        let Some(latex) = latex else { continue };
        let block = latex.contains("\\begin{")
            || d.parent(img)
                .is_some_and(|p| d.tag(p) == "p" && d.children(p).len() == 1);
        let math = clean_math(d, None, &latex, block);
        d.replace_with(img, &[math]);
    }
}

/// hasMathLibrary: a MathJax or KaTeX script on the page.
pub fn has_math_library(d: &Dom) -> bool {
    sel!("script")
        .all(d, 0)
        .into_iter()
        .any(|s| match d.attr(s, "src") {
            Some(src) => {
                let src = src.to_lowercase();
                src.contains("mathjax") || src.contains("katex")
            }
            None => {
                let t = d.text_content(s);
                t.to_lowercase().contains("katex")
                    || t.match_indices("MathJax").any(|(i, m)| {
                        let rest = t[i + m.len()..].trim_start_matches(js::is_space);
                        rest.starts_with('.') || rest.starts_with('=')
                    })
            }
        })
}

/// One LATEX_DELIM_RE match in `t` at or after `from`: (start, end, latex, block, backslash).
fn delimited(t: &str, from: usize) -> Option<(usize, usize, String, bool, bool)> {
    let mut i = from;
    while i < t.len() {
        let rest = &t[i..];
        let closed = |open: &str, close: &str| {
            let body = &rest[open.len()..];
            let first = body.chars().next()?.len_utf8();
            body[first..]
                .find(close)
                .map(|j| (&body[..first + j], open.len() + first + j + close.len()))
        };
        if rest.starts_with("$$")
            && let Some((b, n)) = closed("$$", "$$")
        {
            return Some((i, i + n, b.to_owned(), true, false));
        }
        if rest.starts_with("\\[")
            && let Some((b, n)) = closed("\\[", "\\]")
        {
            return Some((i, i + n, b.to_owned(), true, true));
        }
        if let Some(body) = rest.strip_prefix('$')
            && let Some(j) = body.find('$')
        {
            let b = &body[..j];
            let ok = b.chars().next().is_some_and(|c| !js::is_space(c))
                && b.chars().last().is_some_and(|c| !js::is_space(c));
            if ok {
                return Some((i, i + j + 2, b.to_owned(), false, false));
            }
        }
        if rest.starts_with("\\(")
            && let Some((b, n)) = closed("\\(", "\\)")
        {
            return Some((i, i + n, b.to_owned(), false, true));
        }
        i += rest.chars().next().map_or(1, char::len_utf8);
    }
    None
}

/// wrapRawLatexDelimiters: on a page with a math library and no rendered math, raw LaTeX in text
/// becomes math elements.
pub fn wrap_raw_latex_delimiters(d: &mut Dom, root: usize, math_library: bool) {
    if !math_library || sel!(MATH_FAST_CHECK).first(d, root).is_some() {
        return;
    }
    let mut texts = Vec::new();
    fn walk(d: &Dom, n: usize, out: &mut Vec<usize>) {
        if d.is_text(n) {
            out.push(n);
        } else if d.is_element(n)
            && !matches!(
                d.tag(n),
                "pre" | "code" | "script" | "style" | "math" | "svg" | "textarea"
            )
        {
            for c in d.children(n) {
                walk(d, c, out);
            }
        }
    }
    walk(d, root, &mut texts);
    for node in texts {
        let text = d.data(node).to_owned();
        if !text.contains('$') && !text.contains("\\(") && !text.contains("\\[") {
            continue;
        }
        let mut parts: Vec<Result<String, (String, bool)>> = Vec::new();
        let (mut last, mut from, mut any_block) = (0, 0, false);
        while let Some((s, e, body, block, backslash)) = delimited(&text, from) {
            let latex = js::trim(&body).to_owned();
            let has_cmd = latex.contains(['_', '^', '{', '}'])
                || latex
                    .as_bytes()
                    .windows(2)
                    .any(|w| w[0] == b'\\' && w[1].is_ascii_alphabetic());
            if !backslash && !has_cmd {
                from = s + text[s..].chars().next().map_or(1, char::len_utf8);
                continue;
            }
            if last < s {
                parts.push(Ok(text[last..s].to_owned()));
            }
            any_block |= block;
            parts.push(Err((latex, block)));
            last = e;
            from = e;
        }
        if parts.is_empty() {
            continue;
        }
        if last < text.len() {
            parts.push(Ok(text[last..].to_owned()));
        }
        if any_block {
            let surrounded = parts
                .iter()
                .any(|p| matches!(p, Ok(s) if !js::trim(s).is_empty()));
            let others = d.parent(node).is_some_and(|p| {
                d.children(p).into_iter().any(|n| {
                    n != node && (d.is_element(n) || !js::trim(&d.text_content(n)).is_empty())
                })
            });
            if surrounded || others {
                for p in &mut parts {
                    if let Err((_, b)) = p {
                        *b = false;
                    }
                }
            }
        }
        let new: Vec<usize> = parts
            .into_iter()
            .map(|p| match p {
                Ok(s) => d.text(&s),
                Err((latex, block)) => clean_math(d, None, &latex, block),
            })
            .collect();
        d.replace_with(node, &new);
    }
}

const MATHML_NAMES: &[&str] = &[
    "annotation",
    "maction",
    "math",
    "menclose",
    "merror",
    "mfenced",
    "mfrac",
    "mi",
    "mmultiscripts",
    "mn",
    "mo",
    "mover",
    "mpadded",
    "mphantom",
    "mprescripts",
    "mroot",
    "mrow",
    "ms",
    "mspace",
    "msqrt",
    "mstyle",
    "msub",
    "msubsup",
    "msup",
    "mtable",
    "mtd",
    "mtext",
    "mtr",
    "munder",
    "munderover",
    "none",
    "semantics",
];
const COMPLEX_MATHML: &[&str] = &[
    "menclose",
    "mfrac",
    "mmultiscripts",
    "mover",
    "mroot",
    "msqrt",
    "msub",
    "msubsup",
    "msup",
    "mtable",
    "mtd",
    "mtr",
    "munder",
    "munderover",
];

/// markdown.ts `extractLatex`: the LaTeX Turndown writes for a math element.
pub fn extract_latex(d: &Dom, el: usize) -> String {
    if let Some(a) = annotation(d, el) {
        let t = js::trim(&d.text_content(a)).to_owned();
        if !t.is_empty() {
            return t;
        }
    }
    let has_mathml = d
        .element_children(el)
        .iter()
        .any(|&c| MATHML_NAMES.contains(&d.tag(c)));
    let complex = d
        .descendants(el)
        .iter()
        .chain([&el])
        .any(|&x| COMPLEX_MATHML.contains(&d.tag(x)));
    let trusted = |v: &str| {
        let likely = v.contains('\\') || v.contains(['_', '^', '{', '}', '$', '&']);
        if likely {
            return true;
        }
        let t = js::trim(v);
        !t.is_empty() && !complex && !hyphenated_words(t)
    };
    let latex = d.attr(el, "data-latex");
    let alttext = d.attr(el, "alttext");
    for v in [latex, alttext]
        .into_iter()
        .flatten()
        .filter(|v| !v.is_empty())
    {
        if !has_mathml || trusted(v) {
            return js::trim(v).to_owned();
        }
    }
    if d.tag(el) == "math" && has_mathml {
        let converted = mathml_to_latex(d, el);
        if !converted.is_empty() {
            return converted;
        }
    }
    latex
        .or(alttext)
        .map(|v| js::trim(v).to_owned())
        .unwrap_or_default()
}

/// `/[a-zA-Z]{3,}-[a-zA-Z]{2,}/`.
fn hyphenated_words(t: &str) -> bool {
    let b = t.as_bytes();
    b.iter().enumerate().any(|(i, &c)| {
        c == b'-'
            && i >= 3
            && b[i - 3..i].iter().all(u8::is_ascii_alphabetic)
            && b.get(i + 1..i + 3)
                .is_some_and(|r| r.iter().all(u8::is_ascii_alphabetic))
    })
}

/// mathml-to-latex's `MathMLToLaTeX.convert`, for the common elements: tokens, rows, fractions,
/// scripts, roots, over and under. shortcut: tables, mmultiscripts and mfenced read as rows;
/// extend when pages need them.
pub fn mathml_to_latex(d: &Dom, math: usize) -> String {
    js::trim(&node_latex(d, math)).to_owned()
}

fn children_latex(d: &Dom, el: usize) -> String {
    let parts: Vec<String> = d
        .element_children(el)
        .into_iter()
        .map(|c| node_latex(d, c))
        .filter(|s| !s.is_empty())
        .collect();
    parts.join(" ")
}

fn group(s: String) -> String {
    format!("{{{s}}}")
}

fn node_latex(d: &Dom, el: usize) -> String {
    let kids = d.element_children(el);
    let kid = |i: usize| kids.get(i).map(|&k| node_latex(d, k)).unwrap_or_default();
    match d.tag(el) {
        "mi" | "mn" => symbols(js::trim(&d.text_content(el))),
        "mo" => {
            let t = js::trim(&d.text_content(el)).to_owned();
            match t.as_str() {
                "(" | "[" | "|" => t,
                _ => symbols(&t),
            }
        }
        "mtext" | "ms" => {
            let t = d.text_content(el);
            if js::trim(&t).is_empty() {
                String::new()
            } else {
                format!("\\text{{{t}}}")
            }
        }
        "mspace" | "annotation" | "annotation-xml" | "none" | "mprescripts" => String::new(),
        "semantics" => kid(0),
        "mfrac" => format!("\\frac{}{}", group(kid(0)), group(kid(1))),
        "msqrt" => format!("\\sqrt{}", group(children_latex(d, el))),
        "mroot" => format!("\\sqrt[{}]{}", kid(1), group(kid(0))),
        "msup" => format!("{}^{}", kid(0), group(kid(1))),
        "msub" => format!("{}_{}", kid(0), group(kid(1))),
        "msubsup" => format!("{}_{}^{}", kid(0), group(kid(1)), group(kid(2))),
        "mover" => match kid(1).as_str() {
            "^" | "\\hat" => format!("\\hat{}", group(kid(0))),
            "\\rightarrow" | "\\to" => format!("\\vec{}", group(kid(0))),
            "~" => format!("\\tilde{}", group(kid(0))),
            "\\bar" | "‾" | "¯" | "_" => format!("\\bar{}", group(kid(0))),
            "." | "˙" => format!("\\dot{}", group(kid(0))),
            o => format!("\\overset{}{}", group(o.to_owned()), group(kid(0))),
        },
        "munder" => format!("\\underset{}{}", group(kid(1)), group(kid(0))),
        "munderover" => format!("{}_{}^{}", kid(0), group(kid(1)), group(kid(2))),
        "mrow" => {
            let inner = children_latex(d, el);
            let first = kids
                .first()
                .map(|&k| js::trim(&d.text_content(k)).to_owned());
            let last = kids
                .last()
                .map(|&k| js::trim(&d.text_content(k)).to_owned());
            match (first.as_deref(), last.as_deref(), kids.len() > 1) {
                (Some(o @ ("(" | "[" | "|")), Some(c @ (")" | "]" | "|")), true)
                    if d.tag(kids[0]) == "mo" && d.tag(kids[kids.len() - 1]) == "mo" =>
                {
                    let mid: Vec<String> = kids[1..kids.len() - 1]
                        .iter()
                        .map(|&k| node_latex(d, k))
                        .filter(|s| !s.is_empty())
                        .collect();
                    format!("\\left{o}{}\\right{c}", mid.join(" "))
                }
                _ => inner,
            }
        }
        _ => children_latex(d, el),
    }
}

/// The LaTeX command of a token's character, or the text as it is.
fn symbols(t: &str) -> String {
    let mut out = String::new();
    for c in t.chars() {
        let cmd = match c {
            '\u{2061}'..='\u{2064}' => continue,
            'α' => "\\alpha",
            'β' => "\\beta",
            'γ' => "\\gamma",
            'δ' => "\\delta",
            'ε' | 'ϵ' => "\\epsilon",
            'ζ' => "\\zeta",
            'η' => "\\eta",
            'θ' => "\\theta",
            'ι' => "\\iota",
            'κ' => "\\kappa",
            'λ' => "\\lambda",
            'μ' => "\\mu",
            'ν' => "\\nu",
            'ξ' => "\\xi",
            'π' => "\\pi",
            'ρ' => "\\rho",
            'σ' => "\\sigma",
            'τ' => "\\tau",
            'υ' => "\\upsilon",
            'φ' | 'ϕ' => "\\phi",
            'χ' => "\\chi",
            'ψ' => "\\psi",
            'ω' => "\\omega",
            'Γ' => "\\Gamma",
            'Δ' => "\\Delta",
            'Θ' => "\\Theta",
            'Λ' => "\\Lambda",
            'Ξ' => "\\Xi",
            'Π' => "\\Pi",
            'Σ' => "\\Sigma",
            'Φ' => "\\Phi",
            'Ψ' => "\\Psi",
            'Ω' => "\\Omega",
            '∑' => "\\sum",
            '∏' => "\\prod",
            '∫' => "\\int",
            '∞' => "\\infty",
            '≤' => "\\leq",
            '≥' => "\\geq",
            '≠' => "\\neq",
            '≈' => "\\approx",
            '×' => "\\times",
            '÷' => "\\div",
            '±' => "\\pm",
            '⋅' | '·' => "\\cdot",
            '→' => "\\rightarrow",
            '←' => "\\leftarrow",
            '⇒' => "\\Rightarrow",
            '∈' => "\\in",
            '∉' => "\\notin",
            '⊂' => "\\subset",
            '⊆' => "\\subseteq",
            '∪' => "\\cup",
            '∩' => "\\cap",
            '∀' => "\\forall",
            '∃' => "\\exists",
            '∂' => "\\partial",
            '∇' => "\\nabla",
            '√' => "\\sqrt",
            '…' => "\\ldots",
            '−' => "-",
            '′' => "'",
            _ => {
                out.push(c);
                continue;
            }
        };
        if !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
        out.push_str(cmd);
        out.push(' ');
    }
    js::trim(&out).to_owned()
}

/// vouch.rs' fraction: `\frac{x}{y}` of two ASCII letters, as temml writes it.
/// The two letters of `\frac{x}{y}`.
pub fn frac(latex: &str) -> Option<(char, char)> {
    let rest = latex.strip_prefix("\\frac{")?;
    let mut c = rest.chars();
    let (x, close, open, y, end) = (c.next()?, c.next()?, c.next()?, c.next()?, c.next()?);
    (c.next().is_none()
        && close == '}'
        && open == '{'
        && end == '}'
        && x.is_ascii_alphabetic()
        && y.is_ascii_alphabetic())
    .then_some((x, y))
}

/// A math element as Defuddle's content holds it after its attributes are stripped (blank text
/// between the two mi allowed).
pub fn is_frac_element(d: &Dom, math: usize) -> bool {
    let attrs = d.attrs(math);
    let names: Vec<&str> = attrs.iter().map(|(n, _)| n.as_str()).collect();
    let latex = d.attr(math, "data-latex").unwrap_or_default();
    let Some((x, y)) = frac(latex) else {
        return false;
    };
    if names != ["data-latex", "display", "xmlns"]
        || !matches!(d.attr(math, "display"), Some("block" | "inline"))
        || d.attr(math, "xmlns") != Some(MATHML)
    {
        return false;
    }
    let [mfrac] = d.children(math)[..] else {
        return false;
    };
    if d.tag(mfrac) != "mfrac" || !d.attrs(mfrac).is_empty() {
        return false;
    }
    let mis: Vec<usize> = d
        .children(mfrac)
        .into_iter()
        .filter(|&k| !(d.is_text(k) && d.data(k).chars().all(|c| c == ' ')))
        .collect();
    let mi = |n: usize, l: char| {
        d.is_element(n)
            && d.tag(n) == "mi"
            && d.attrs(n).is_empty()
            && d.text_content(n) == l.to_string()
            && d.children(n).len() == 1
    };
    matches!(mis[..], [a, b] if mi(a, x) && mi(b, y))
}
