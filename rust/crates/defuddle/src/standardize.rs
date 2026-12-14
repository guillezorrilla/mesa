//! standardize.ts `standardizeContent` and the footnote and callout passes before it
//! (elements/footnotes.ts, elements/callouts.ts): the html-markdown unit's standardize steps, with
//! this port's imageRules (image_rules.rs) in their place.

use html_markdown::dom::Dom;

/// standardizeFootnotes and standardizeCallouts on `main`.
pub fn footnotes_and_callouts(d: &mut Dom, main: usize) {
    crate::footnotes::adopt_external_footnotes(d, main);
    crate::footnotes::standardize_footnotes(d, main);
    crate::callouts::standardize_callouts(d, main);
}

/// standardizeContent on `main`; `math_library`: the page loads MathJax or KaTeX.
pub fn standardize_content(d: &mut Dom, main: usize, title: &str, math_library: bool) {
    html_markdown::standardize::standardize(
        d,
        main,
        title,
        math_library,
        &mut crate::image_rules::image_rules,
    );
}

#[cfg(test)]
mod tests {
    use crate::defuddle::Defuddle;

    fn page(body: &str) -> String {
        let html = format!(
            "<!DOCTYPE html><html><head><title>Copper notes</title></head><body><article><h1>Copper notes</h1>{body}</article></body></html>"
        );
        Defuddle::new(&html, "https://example.org/a")
            .parse(true)
            .content
    }

    #[test]
    fn standardizes_what_it_vouches_for() {
        let words = "river lantern orbit cedar maple ".repeat(50);
        let got = page(&format!(
            "<hr><div><p>{words}</p></div><h1>Next</h1><pre><code class=\"language-js\">x()</code></pre>"
        ));
        assert!(got.starts_with("<article><p>river"), "{got}");
        assert!(got.contains("<h2>Next</h2>"), "{got}");
        assert!(
            got.contains(r#"<code class="language-js" data-lang="js">"#),
            "{got}"
        );
    }

    #[test]
    fn rebuilds_a_figure_with_a_caption() {
        let words = "river lantern orbit cedar maple ".repeat(50);
        let got = page(&format!(
            "<p>{words}</p><figure><img src=\"/a.png\" alt=\"a copper lantern\"><img src=\"/b.png\" alt=\"\"></figure><figure><img src=\"/c.png\" alt=\"short\"></figure>"
        ));
        assert!(
            got.contains(r#"<figure><img src="https://example.org/a.png" alt="a copper lantern"> <figcaption>a copper lantern</figcaption></figure>"#),
            "{got}"
        );
        assert!(
            got.contains(r#"<figure><img src="https://example.org/c.png" alt="short"></figure>"#),
            "{got}"
        );
    }

    #[test]
    fn standardizes_math_media_and_custom_elements() {
        let words = "river lantern orbit cedar maple ".repeat(50);
        let got = page(&format!(
            "<p>{words}</p><p>Lead <span class=\"katex\"><span class=\"katex-mathml\"><math><semantics><mi>x</mi><annotation encoding=\"application/x-tex\">x^2</annotation></semantics></math></span></span></p><p><video src=\"/a.mp4\"></video></p><x-card><p>Card text</p></x-card>"
        ));
        assert!(got.contains(r#"<math data-latex="x^2" display="inline" xmlns="http://www.w3.org/1998/Math/MathML">"#), "{got}");
        assert!(
            got.contains(r#"<video controls src="https://example.org/a.mp4">"#),
            "{got}"
        );
        assert!(
            !got.contains("x-card") && got.contains("<p>Card text</p>"),
            "{got}"
        );
    }
}
