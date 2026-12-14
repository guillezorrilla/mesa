//! elements/images.ts `imageRules` as standardizeElements runs them, in order: `picture`, lazy
//! images, `span:has(img)`, then `figure, p:has([class*="caption"])`. shortcut: the
//! `uni-image-full-width` rule is left out; such an element reads as a div around its image.

use html_markdown::dom::Dom;
use html_markdown::js;

use crate::constants::sel;
use crate::utils::{re, test, trimmed_text};

/// The image rules on `main`.
pub fn image_rules(d: &mut Dom, main: usize) {
    for el in sel!("picture").all(d, main) {
        picture(d, el);
    }
    for el in sel!(r#"img[data-src], img[data-srcset], img[loading="lazy"], img.lazy, img.lazyload, img[src^="data:image/svg+xml"]"#).all(d, main) {
        lazy_image(d, el);
    }
    for span in sel!("span:has(img)").all(d, main) {
        if !d.contains(main, span)
            || d.element_children(span)
                .iter()
                .any(|&c| html_markdown::standardize::BLOCK_LEVEL.contains(&d.tag(c)))
        {
            continue;
        }
        // An image with a meaningful caption becomes its figure, else the image alone.
        let new = match figure(d, span) {
            Some(f) => f,
            None => match main_image(d, span) {
                Some(img) => d.clone_node(img),
                None => continue,
            },
        };
        d.replace_with(span, &[new]);
    }
    for el in sel!(r#"figure, p:has([class*="caption"])"#).all(d, main) {
        if let Some(figure) = figure(d, el) {
            d.replace_with(el, &[figure]);
        }
    }
}

/// The `picture` rule: the best source's srcset (and its first URL as src) onto the image, the
/// sources gone.
fn picture(d: &mut Dom, el: usize) {
    let sources = sel!("source").all(d, el);
    let Some(img) = sel!("img").first(d, el) else {
        if let Some(best) = select_best_source(d, &sources) {
            let srcset = d.attr(best, "srcset").unwrap_or_default().to_owned();
            if !srcset.is_empty() {
                let new = d.element("img");
                apply_srcset(d, &srcset, new);
                for c in d.children(el) {
                    d.remove(c);
                }
                d.append(el, new);
            }
        }
        return;
    };
    let mut best_srcset = String::new();
    let mut best_src = None;
    if let Some(best) = select_best_source(d, &sources) {
        best_srcset = d.attr(best, "srcset").unwrap_or_default().to_owned();
        if !best_srcset.is_empty() {
            best_src = first_srcset_url(&best_srcset);
        }
    }
    if !best_srcset.is_empty() {
        d.set_attr(img, "srcset", &best_srcset);
    }
    match best_src {
        Some(src) if valid_image_url(&src) => d.set_attr(img, "src", &src),
        _ => {
            if d.attr(img, "src").is_none()
                || !valid_image_url(d.attr(img, "src").unwrap_or_default())
            {
                let own = d.attr(img, "srcset").unwrap_or_default().to_owned();
                let from = if own.is_empty() { best_srcset } else { own };
                if let Some(first) = first_srcset_url(&from).filter(|u| valid_image_url(u)) {
                    d.set_attr(img, "src", &first);
                }
            }
        }
    }
    for s in sources {
        d.remove(s);
    }
}

/// The lazy-image rule: data-src and data-srcset, or another attribute holding an image URL, as
/// the image's own; the lazy-loading marks gone.
fn lazy_image(d: &mut Dom, el: usize) {
    let src = d.attr(el, "src").unwrap_or_default().to_owned();
    if (base64_placeholder(&src) || src.starts_with("data:image/svg+xml")) && better_source(d, el) {
        d.remove_attr(el, "src");
    }
    if let Some(v) = d
        .attr(el, "data-src")
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        && d.attr(el, "src").is_none_or(str::is_empty)
    {
        d.set_attr(el, "src", &v);
    }
    if let Some(v) = d
        .attr(el, "data-srcset")
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        && d.attr(el, "srcset").is_none_or(str::is_empty)
    {
        d.set_attr(el, "srcset", &v);
    }
    // A live walk of the attributes: linkedom puts a new one first, so the walk can see one again.
    let mut i = 0;
    while let Some((name, value)) = d.attrs(el).get(i).cloned() {
        i += 1;
        if ["src", "srcset", "alt"].contains(&name.as_str()) || value.starts_with(['{', '[']) {
            continue;
        }
        if test(re!(r"\.(jpg|jpeg|png|webp)\s+\d"), &value) {
            d.set_attr(el, "srcset", &value);
        } else if test(re!(r"^\s*\S+\.(jpg|jpeg|png|webp)\S*\s*$"), &value) {
            let absolute = |s: &str| test(re!(r"^https?:\/\/"), s);
            if !absolute(d.attr(el, "src").unwrap_or_default()) || absolute(&value) {
                d.set_attr(el, "src", &value);
            }
        }
    }
    crate::utils::remove_classes(d, el, &["lazy", "lazyload"]);
    for name in ["data-ll-status", "data-src", "data-srcset", "loading"] {
        d.remove_attr(el, name);
    }
}

/// The figure rule: a figure (or a paragraph holding a caption) with an image and a meaningful
/// caption becomes that image and the caption's text; `None` leaves it as it is.
fn figure(d: &mut Dom, el: usize) -> Option<usize> {
    if !is_image(d, el) && sel!("img, video, picture, source").first(d, el).is_none() {
        return None;
    }
    let image = main_image(d, el)?;
    let caption = find_caption(d, el)?;
    let text = match caption {
        Caption::Element(c) => trimmed_text(d, c),
        Caption::Alt(ref alt) => js::trim(alt).to_owned(),
    };
    if !html_markdown::standardize::meaningful_caption(&text) {
        return None;
    }
    // extractUniqueCaptionContent: the caption's distinct trimmed texts, joined by spaces, which
    // createFigureWithCaption parses as HTML.
    let unique = match caption {
        Caption::Element(c) => unique_texts(d, c).join(" "),
        Caption::Alt(alt) => js::trim(&alt).to_owned(),
    };
    let image = main_image(d, el).unwrap_or(image);
    let figure = d.element("figure");
    let copy = d.clone_node(image);
    d.append(figure, copy);
    let figcaption = d.element("figcaption");
    if unique.contains(['<', '&']) {
        let frag = html_markdown::parse::parse(&unique);
        for c in frag.children(html_markdown::dom::BODY) {
            let n = d.adopt(&frag, c);
            d.append(figcaption, n);
        }
    } else {
        let t = d.text(&unique);
        d.append(figcaption, t);
    }
    d.append(figure, figcaption);
    Some(figure)
}

enum Caption {
    Element(usize),
    /// The image's alt, as the text of a new div.
    Alt(String),
}

fn is_image(d: &Dom, el: usize) -> bool {
    matches!(d.tag(el), "img" | "video" | "picture" | "source")
}

/// `findMainImage`.
fn main_image(d: &Dom, el: usize) -> Option<usize> {
    if is_image(d, el) {
        return Some(el);
    }
    if let Some(p) = sel!("picture").first(d, el) {
        return Some(p);
    }
    let imgs = sel!("img").all(d, el);
    let found = imgs.iter().copied().find(|&img| {
        let src = d.attr(img, "src").unwrap_or_default();
        !src.starts_with("data:image/svg+xml")
            && !base64_placeholder(src)
            && !(js::trim(d.attr(img, "alt").unwrap_or_default()).is_empty() && imgs.len() > 1)
    });
    found
        .or_else(|| sel!("video").first(d, el))
        .or_else(|| sel!("source").first(d, el))
        .or_else(|| sel!("img, picture, source, video").first(d, el))
}

/// `findCaption`.
fn find_caption(d: &Dom, el: usize) -> Option<Caption> {
    if let Some(f) = sel!("figcaption").first(d, el) {
        return Some(Caption::Element(f));
    }
    let candidates = sel!(r#"[class*="caption"], [class*="description"], [class*="alt"], [class*="title"], [class*="credit"], [class*="text"], [class*="post-thumbnail-text"], [class*="image-caption"], [class*="photo-caption"], [aria-label], [title]"#).all(d, el);
    if let Some(&c) = candidates
        .iter()
        .find(|&&c| !is_image(d, c) && !trimmed_text(d, c).is_empty())
    {
        return Some(Caption::Element(c));
    }
    if let Some(img) = sel!("img").first(d, el)
        && let Some(alt) = d.attr(img, "alt")
        && !js::trim(alt).is_empty()
    {
        return Some(Caption::Alt(alt.to_owned()));
    }
    if let Some(parent) = d.parent(el) {
        for s in d.element_children(parent) {
            if s == el {
                continue;
            }
            let captioned = crate::utils::class_list(d, s).iter().any(|c| {
                ["caption", "credit", "text", "description"]
                    .iter()
                    .any(|k| c.contains(k))
            });
            if captioned && !trimmed_text(d, s).is_empty() {
                return Some(Caption::Element(s));
            }
        }
    }
    const TEXT: [&str; 7] = ["em", "strong", "span", "i", "b", "small", "cite"];
    let imgs = sel!("img").all(d, el);
    for &img in &imgs {
        let mut next = d.next_sibling(img);
        while let Some(n) = next {
            if d.is_element(n) && TEXT.contains(&d.tag(n)) && !trimmed_text(d, n).is_empty() {
                return Some(Caption::Element(n));
            }
            next = d.next_sibling(n);
        }
    }
    for &img in &imgs {
        let Some(parent) = d.parent(img) else {
            continue;
        };
        if let Some(t) = sel!("em, strong, span, i, b, small, cite")
            .all(d, parent)
            .into_iter()
            .find(|&t| t != img && !trimmed_text(d, t).is_empty())
        {
            return Some(Caption::Element(t));
        }
    }
    None
}

/// extractUniqueCaptionContent's walk: each text node's trimmed text, once.
fn unique_texts(d: &Dom, el: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in d.children(el) {
        if d.is_text(c) {
            let t = js::trim(d.data(c));
            if !t.is_empty() && !out.iter().any(|o| o == t) {
                out.push(t.to_owned());
            }
        } else if d.is_element(c) {
            for t in unique_texts(d, c) {
                if !out.contains(&t) {
                    out.push(t);
                }
            }
        }
    }
    out
}

/// `isBase64Placeholder`.
fn base64_placeholder(src: &str) -> bool {
    let Some(m) = re!(r"^data:image\/([^;]+);base64,").find(src) else {
        return false;
    };
    let kind = m.group(1).map(|g| &src[g]).unwrap_or_default();
    kind != "svg+xml" && crate::utils::js_len(src) - crate::utils::js_len(&src[m.range()]) < 133
}

/// `isValidImageUrl`.
fn valid_image_url(src: &str) -> bool {
    !src.starts_with("data:")
        && !js::trim(src).is_empty()
        && (test(re!(r"\.(jpg|jpeg|png|webp|gif|avif)(\?.*)?$", "i"), src)
            || src.contains("image")
            || src.contains("img")
            || src.contains("photo"))
}

/// `hasBetterImageSource`.
fn better_source(d: &Dom, el: usize) -> bool {
    if d.attr(el, "data-src").is_some() || d.attr(el, "data-srcset").is_some() {
        return true;
    }
    d.attrs(el)
        .iter()
        .any(|(n, v)| n != "src" && test(re!(r"\.(jpg|jpeg|png|webp|gif)(\?.*)?$", "i"), v))
}

/// `applySrcsetToImage`.
fn apply_srcset(d: &mut Dom, srcset: &str, img: usize) {
    d.set_attr(img, "srcset", srcset);
    if let Some(first) = first_srcset_url(srcset).filter(|u| valid_image_url(u)) {
        d.set_attr(img, "src", &first);
    }
}

/// `extractFirstUrlFromSrcset`.
pub fn first_srcset_url(srcset: &str) -> Option<String> {
    let trimmed = js::trim(srcset);
    if trimmed.is_empty() {
        return None;
    }
    let mut last = 0;
    for m in re!(r"(.+?)\s+(\d+(?:\.\d+)?[wx])").find_iter(trimmed) {
        let mut url = js::trim(m.group(1).map(|g| &trimmed[g]).unwrap_or_default()).to_owned();
        if last > 0 {
            url = crate::utils::replace_all(re!(r"^,\s*"), &url, "");
        }
        last = m.end();
        if url.is_empty() || url.starts_with("data:image/svg+xml") {
            continue;
        }
        return Some(url);
    }
    let first = re!(r"^([^\s]+)").find(trimmed)?;
    let url = &trimmed[first.group(1)?];
    (!url.starts_with("data:image/svg+xml")).then(|| url.to_owned())
}

/// `selectBestSource`.
fn select_best_source(d: &Dom, sources: &[usize]) -> Option<usize> {
    match sources {
        [] => return None,
        [one] => return Some(*one),
        _ => {}
    }
    if let Some(&s) = sources.iter().find(|&&s| d.attr(s, "media").is_none()) {
        return Some(s);
    }
    let mut best = None;
    let mut max = 0.0;
    for &s in sources {
        let srcset = d.attr(s, "srcset").unwrap_or_default();
        if srcset.is_empty() {
            continue;
        }
        let Some(w) = re!(r"\s(\d+)w").find(srcset) else {
            continue;
        };
        let width = crate::utils::parse_int(&srcset[w.group(1).unwrap()]).unwrap_or(0.0);
        let dpr = re!(r"dpr=(\d+(?:\.\d+)?)")
            .find(srcset)
            .and_then(|m| srcset[m.group(1)?].parse::<f64>().ok())
            .unwrap_or(1.0);
        if width * dpr > max {
            max = width * dpr;
            best = Some(s);
        }
    }
    best.or(Some(sources[0]))
}
