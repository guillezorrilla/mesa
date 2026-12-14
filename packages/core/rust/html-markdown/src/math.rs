//! The MathML Defuddle 0.19.4 writes for the one LaTeX shape this port vouches for, `\frac{x}{y}`
//! of two ASCII letters: temml's `<mfrac><mi>x</mi><mi>y</mi></mfrac>` in the clean math element
//! (createCleanMathEl, then the math rule's second pass and the content's whitespace steps).

use crate::dom::Dom;

pub const MATHML: &str = "http://www.w3.org/1998/Math/MathML";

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

/// The math element for a vouched `latex`.
pub fn frac_element(d: &mut Dom, latex: &str, block: bool) -> usize {
    let (x, y) = frac(latex).expect("a vouched fraction");
    let math = d.element("math");
    // createCleanMathEl's order; stripUnwantedAttributes writes them back reversed.
    d.set_attr(math, "xmlns", MATHML);
    d.set_attr(math, "display", if block { "block" } else { "inline" });
    d.set_attr(math, "data-latex", latex);
    let mfrac = d.element("mfrac");
    for (i, letter) in [x, y].into_iter().enumerate() {
        if i == 1 {
            let space = d.text(" ");
            d.append(mfrac, space);
        }
        let mi = d.element("mi");
        let t = d.text(&letter.to_string());
        d.append(mi, t);
        d.append(mfrac, mi);
    }
    d.append(math, mfrac);
    math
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
