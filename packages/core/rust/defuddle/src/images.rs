//! defuddle.ts's image passes over the content: `_deduplicateImages` and `_removeCoverImage`.

use html_markdown::dom::Dom;

use crate::constants::sel;
use crate::utils::{parse_int, re, trim};

fn is_noscript_or(d: &Dom, el: usize, tags: &[&str]) -> bool {
    d.closest(el, |x| tags.contains(&d.tag(x))).is_some()
}

fn usable_src(src: &str) -> bool {
    !src.is_empty() && !src.starts_with("data:")
}

/// `Defuddle._urlWidth`.
fn url_width(d: &Dom, img: usize) -> f64 {
    let src = d.attr(img, "src").unwrap_or_default();
    re!(r"(?:width[=:/]|[/,?&]w[_:=])(\d+)")
        .find(src)
        .and_then(|m| m.group(1))
        .and_then(|g| parse_int(&src[g]))
        .unwrap_or(0.0)
}

/// `_pickBestImage`.
fn pick_best(d: &Dom, a: usize, b: usize) -> usize {
    let tier = |x: usize| {
        if d.attr(x, "srcset").is_some_and(|s| !s.is_empty()) {
            2
        } else if d.closest(x, |p| d.tag(p) == "picture").is_some() {
            1
        } else {
            0
        }
    };
    let (ta, tb) = (tier(a), tier(b));
    if ta != tb {
        return if ta > tb { a } else { b };
    }
    let (wa, wb) = (url_width(d, a), url_width(d, b));
    if wa != wb {
        return if wa > wb { a } else { b };
    }
    a
}

/// `_keepBestImage`.
fn keep_best(d: &mut Dom, group: &[usize]) {
    let mut best = group[0];
    for &other in &group[1..] {
        let winner = pick_best(d, best, other);
        d.remove(if winner == best { other } else { best });
        best = winner;
    }
}

/// `_noVisibleContentBetween`: only blank text between `a` and `b` in document order.
fn nothing_between(d: &Dom, a: usize, b: usize) -> bool {
    let next = |n: usize| -> Option<usize> {
        if let Some(c) = d.first_child(n) {
            return Some(c);
        }
        let mut x = Some(n);
        while let Some(y) = x {
            if let Some(s) = d.next_sibling(y) {
                return Some(s);
            }
            x = d.parent(y);
        }
        None
    };
    let mut node = next(a);
    while let Some(n) = node.filter(|&n| n != b) {
        if d.is_text(n) && !trim(d.data(n)).is_empty() {
            return false;
        }
        node = next(n);
    }
    true
}

/// `_normalizeSrc`.
pub fn normalize_src(url: &str) -> &str {
    let rest = re!(r"^https?:\/\/")
        .find(url)
        .map_or(url, |m| &url[m.end()..]);
    rest.split('?').next().unwrap_or_default()
}

/// `_deduplicateImages`.
pub fn deduplicate_images(d: &mut Dom, body: usize) {
    for figure in sel!("figure").all(d, body) {
        let imgs: Vec<usize> = sel!("img")
            .all(d, figure)
            .into_iter()
            .filter(|&i| !is_noscript_or(d, i, &["noscript"]) && d.parent(i).is_some())
            .collect();
        if imgs.len() < 2 {
            continue;
        }
        let mut groups: Vec<(Option<String>, Vec<usize>)> = Vec::new();
        for img in imgs {
            if !usable_src(d.attr(img, "src").unwrap_or_default()) {
                continue;
            }
            let alt = trim(d.attr(img, "alt").unwrap_or_default());
            let key = (!alt.is_empty()).then(|| alt.to_owned());
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, g)) => g.push(img),
                None => groups.push((key, vec![img])),
            }
        }
        for (key, group) in groups {
            if group.len() < 2 {
                continue;
            }
            let first = d.attr(group[0], "src").map(str::to_owned);
            if key.is_some()
                && group
                    .iter()
                    .all(|&i| d.attr(i, "src").map(str::to_owned) == first)
            {
                continue;
            }
            keep_best(d, &group);
        }
    }
    let imgs = sel!("img").all(d, body);
    for pair in imgs.windows(2) {
        let (img, other) = (pair[0], pair[1]);
        if d.parent(img).is_none() || is_noscript_or(d, img, &["noscript", "figure"]) {
            continue;
        }
        let alt = trim(d.attr(img, "alt").unwrap_or_default()).to_owned();
        let src = d.attr(img, "src").unwrap_or_default().to_owned();
        if alt.is_empty() || !usable_src(&src) {
            continue;
        }
        if d.parent(other).is_none() || is_noscript_or(d, other, &["noscript", "figure"]) {
            continue;
        }
        if trim(d.attr(other, "alt").unwrap_or_default()) != alt {
            continue;
        }
        let other_src = d.attr(other, "src").unwrap_or_default();
        if !usable_src(other_src) || other_src == src || !nothing_between(d, img, other) {
            continue;
        }
        keep_best(d, &[img, other]);
    }
    for img in sel!("img").all(d, body) {
        if d.parent(img).is_none() || is_noscript_or(d, img, &["a", "figure", "noscript"]) {
            continue;
        }
        let src = d.attr(img, "src").unwrap_or_default().to_owned();
        if !usable_src(&src) {
            continue;
        }
        let Some(parent) = d.parent(img) else {
            continue;
        };
        let normalized = normalize_src(&src).to_owned();
        let links: Vec<usize> = d
            .element_children(parent)
            .into_iter()
            .filter(|&c| d.tag(c) == "a" && d.attr(c, "href").is_some())
            .collect();
        for link in links {
            if sel!("img").first(d, link).is_none() {
                continue;
            }
            if normalized == normalize_src(d.attr(link, "href").unwrap_or_default()) {
                d.remove(img);
                break;
            }
        }
    }
}

/// `_getLargestImageSrc`.
fn largest_src(d: &Dom, img: usize) -> String {
    let srcset = d.attr(img, "srcset").unwrap_or_default();
    if srcset.is_empty() {
        return d.attr(img, "src").unwrap_or_default().to_owned();
    }
    let mut best = String::new();
    let mut best_width = 0.0;
    let mut seen = false;
    for m in re!(r"(.+?)\s+(\d+(?:\.\d+)?)w").find_iter(srcset) {
        let mut url = trim(m.group(1).map(|g| &srcset[g]).unwrap_or_default());
        if seen {
            url = re!(r"^,\s*").find(url).map_or(url, |c| &url[c.end()..]);
        }
        seen = true;
        let width: f64 = m
            .group(2)
            .map(|g| &srcset[g])
            .unwrap_or_default()
            .parse()
            .unwrap_or(0.0);
        if !url.is_empty() && width > best_width {
            best_width = width;
            best = url.to_owned();
        }
    }
    let url = if best.is_empty() {
        d.attr(img, "src").unwrap_or_default().to_owned()
    } else {
        best
    };
    let url = crate::utils::replace_all(re!(r",w_\d+"), &url, "");
    crate::utils::replace_all(re!(r",c_\w+"), &url, "")
}

/// `_removeCoverImage`: the largest source of the content image that repeats the metadata image.
pub fn remove_cover_image(d: &mut Dom, body: usize, image: &str) -> Option<String> {
    if image.is_empty() {
        return None;
    }
    let meta = normalize_src(image).to_owned();
    for img in sel!("img").all(d, body) {
        let src = d.attr(img, "src").unwrap_or_default();
        if !usable_src(src) || normalize_src(src) != meta {
            continue;
        }
        let best = largest_src(d, img);
        let captioned = d
            .closest(img, |x| d.tag(x) == "figure")
            .is_some_and(|f| sel!("figcaption").first(d, f).is_some());
        if !captioned {
            d.remove(img);
        }
        return Some(best);
    }
    None
}
