//! defuddle.ts `_sanitizeExtractorHtml`: a site extractor's markup parsed, made safe, its URLs
//! resolved, then standardize.ts `standardizeExtractorOutput`.

use html_markdown::dom::{BODY, Dom};

use crate::comments::is_extractor_class;
use crate::defuddle::{resolve_relative_urls, strip_unsafe_elements};
use crate::utils::{re, split};

/// The extractor's `html`, as Defuddle hands it back, against `base_url`.
pub fn sanitize(html: &str, base_url: &str) -> Result<String, &'static str> {
    if html.is_empty() {
        return Ok(String::new());
    }
    // parseHTML into a div: htmlparser2 reads the fragment the same inside a body's div.
    let page = format!("<!doctype html><html><head></head><body><div>{html}</div></body></html>");
    let mut d = html_markdown::parse::parse_document(&page)
        .ok_or("extractor markup linkedom's parse was not ported for")?;
    let container = match d.children(BODY)[..] {
        [c] if d.tag(c) == "div" => c,
        _ => return Err("extractor markup that closes its container"),
    };
    strip_unsafe_elements(&mut d, container);
    resolve_relative_urls(&mut d, container, base_url)?;
    strip_unwanted_attributes(&mut d, container);
    html_markdown::standardize::remove_empty_elements(&mut d, container);
    html_markdown::standardize::strip_extra_br_elements(&mut d, container);
    html_markdown::serialize::inner_html(&d, container)
        .ok_or("svg or math in extractor output, which the serializer does not write")
}

/// `stripUnwantedAttributes(element, false, true)`: extractor classes and data-defuddle kept.
fn strip_unwanted_attributes(d: &mut Dom, el: usize) {
    let mut all = vec![el];
    all.extend(d.descendants(el));
    for n in all {
        if d.closest(n, |x| d.tag(x) == "svg").is_some() {
            d.remove_attr(n, "class");
            continue;
        }
        let tag = d.tag(n).to_owned();
        for (name, value) in d.attrs(n).to_vec() {
            let lower = name.to_lowercase();
            let special = (lower == "id"
                && (value.starts_with("fnref:")
                    || value.starts_with("fn:")
                    || value == "footnotes"))
                || (lower == "class"
                    && ((tag == "code" && value.starts_with("language-"))
                        || value == "footnote-backref"
                        || value == "callout"
                        || value.starts_with("callout-")))
                || lower == "data-defuddle";
            if special {
                continue;
            }
            if lower == "class" {
                let kept: Vec<&str> = split(re!(r"\s+"), &value)
                    .into_iter()
                    .filter(|t| is_extractor_class(t))
                    .collect();
                let kept = kept.join(" ");
                if !kept.is_empty() {
                    if kept != value {
                        d.set_attr(n, &name, &kept);
                    }
                    continue;
                }
            }
            if !html_markdown::standardize::ALLOWED_ATTRIBUTES.contains(&lower.as_str()) {
                d.remove_attr(n, &name);
            }
        }
    }
}
