//! removals/content-patterns.ts: clutter recognised by its text and place, not its markup.

use html_markdown::dom::Dom;
use html_markdown::url::Base;

use crate::constants::{CONTENT_ELEMENT_NO_IMG_SELECTOR, CONTENT_ELEMENT_SELECTOR, sel};
use crate::content_boundary::{find_content_start, is_above};
use crate::utils::{
    by_tag, count_words, id, index_of, is_node_before, js_len, js_prefix, next_element,
    normalize_text, prev_element, re, split, strip_all, test, text, trim, trimmed_text, words_of,
};

/// `CONTENT_DATE_PATTERN`.
pub fn content_date(text: &str) -> bool {
    test(
        re!(
            r"(?:(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*\s+\d{1,2}|\d{1,2}(?:st|nd|rd|th)?\s+(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*|\d{4}[-/]\d{1,2}[-/]\d{1,2})",
            "i"
        ),
        text,
    )
}

/// `removeEyebrowLabel`: a short label just before the first heading.
pub fn remove_eyebrow_label(d: &mut Dom, main: usize) {
    let Some(heading) = sel!("h1")
        .first(d, main)
        .or_else(|| sel!("h2").first(d, main))
    else {
        return;
    };
    let mut current = heading;
    while let Some(p) = d.parent(current).filter(|&p| p != main && d.is_element(p)) {
        if prev_element(d, current).is_some() {
            break;
        }
        current = p;
    }
    let Some(prev) = prev_element(d, current) else {
        return;
    };
    let text = trimmed_text(d, prev);
    let words = count_words(&text);
    if !(1..=6).contains(&words)
        || js_len(&text) > 40
        || test(re!(r"[.!?]"), &text)
        || content_date(&text)
    {
        return;
    }
    let block = sel!(
        "img, picture, video, iframe, figure, table, pre, code, time, [datetime], h1, h2, h3, h4, h5, h6, ul, ol, blockquote"
    );
    if block.first(d, prev).is_some() {
        return;
    }
    d.remove(prev);
}

const HEADINGS: &str = "h1, h2, h3, h4, h5, h6";

fn is_heading(d: &Dom, el: usize) -> bool {
    matches!(d.tag(el), "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

fn is_or_contains_heading(d: &Dom, el: usize) -> bool {
    is_heading(d, el) || sel!(HEADINGS).first(d, el).is_some()
}

fn metadata_label(text: &str) -> bool {
    test(
        re!(
            r"^(?:date|published|updated|posted|from|to|subject)\s*:",
            "i"
        ),
        text,
    )
}

fn sentence_punct(text: &str) -> bool {
    test(re!(r"[.!?]"), text)
}

fn is_newsletter_element(d: &Dom, el: usize, max_words: usize) -> bool {
    let text = trimmed_text(d, el);
    let words = count_words(&text);
    if words < 2 || words > max_words || sel!(CONTENT_ELEMENT_SELECTOR).first(d, el).is_some() {
        return false;
    }
    let mut spaced = String::new();
    let mut at = 0;
    for m in re!(r"([a-z])([A-Z])").find_iter(&text) {
        spaced.push_str(&text[at..m.start()]);
        spaced.push_str(&text[m.start()..m.end()].chars().take(1).collect::<String>());
        spaced.push(' ');
        spaced.push_str(&text[m.start()..m.end()].chars().skip(1).collect::<String>());
        at = m.end();
    }
    spaced.push_str(&text[at..]);
    let normalized = spaced.replace(['\u{2018}', '\u{2019}'], "'");
    test(
        re!(
            r"\bsubscribe\b[\s\S]{0,40}\bnewsletter\b|\bnewsletter\b[\s\S]{0,40}\bsubscribe\b|\bsign[- ]up\b[\s\S]{0,80}\b(?:newsletter|email alert)|\b(?:don[’']?t (?:want to )?miss|never miss)\b[\s\S]{0,80}\b(?:latest|best|exclusive|reports?|updates?|source)",
            "i"
        ),
        &normalized,
    )
}

fn p_words(d: &Dom, el: usize) -> usize {
    count_words(&text(d, el))
}

fn has_following_prose(d: &Dom, el: usize) -> bool {
    let mut sibling = next_element(d, el);
    while let Some(s) = sibling {
        if d.tag(s) == "p" && p_words(d, s) >= 25 {
            return true;
        }
        if by_tag(d, s, "p").iter().any(|&p| p_words(d, p) >= 25) {
            return true;
        }
        sibling = next_element(d, s);
    }
    false
}

fn preceding_prose_words(d: &Dom, el: usize, main: usize) -> usize {
    let mut words = 0;
    let mut node = Some(el);
    while let Some(n) = node.filter(|&n| n != main) {
        let mut sibling = prev_element(d, n);
        while let Some(s) = sibling {
            if d.tag(s) == "p" {
                words += p_words(d, s);
            } else {
                words += by_tag(d, s, "p")
                    .iter()
                    .map(|&p| p_words(d, p))
                    .sum::<usize>();
            }
            sibling = prev_element(d, s);
        }
        node = d.parent(n);
    }
    words
}

fn walk_up_to_wrapper(d: &Dom, el: usize, text: &str, main: usize) -> usize {
    let mut target = el;
    while let Some(p) = d.parent(target).filter(|&p| p != main) {
        if trimmed_text(d, p) != text {
            break;
        }
        target = p;
    }
    target
}

fn is_labeled_metadata(d: &Dom, el: usize, main: usize) -> bool {
    let mut current = Some(el);
    while let Some(c) = current.filter(|&c| c != main) {
        let text = trimmed_text(d, c);
        if count_words(&text) > 15 {
            break;
        }
        if metadata_label(&text) {
            return true;
        }
        current = d.parent(c);
    }
    false
}

fn remove_trailing_siblings(d: &mut Dom, el: usize, remove_self: bool) {
    let mut sibling = next_element(d, el);
    while let Some(s) = sibling {
        let next = next_element(d, s);
        if id(d, s) != "footnotes" {
            d.remove(s);
        }
        sibling = next;
    }
    if remove_self {
        d.remove(el);
    }
}

fn remove_trailing_with_cascade(d: &mut Dom, target: usize, main: usize) {
    let mut ancestors = Vec::new();
    let mut anc = d.parent(target);
    while let Some(a) = anc.filter(|&a| a != main) {
        ancestors.push(a);
        anc = d.parent(a);
    }
    remove_trailing_siblings(d, target, true);
    for a in ancestors {
        remove_trailing_siblings(d, a, false);
    }
}

fn walk_up_isolated(d: &Dom, el: usize, main: usize) -> usize {
    let mut target = el;
    while let Some(p) = d.parent(target).filter(|&p| p != main) {
        let mut preceding = 0;
        let mut sib = prev_element(d, target);
        while let Some(s) = sib {
            preceding += p_words(d, s);
            if preceding > 10 {
                break;
            }
            sib = prev_element(d, s);
        }
        if preceding > 10 {
            break;
        }
        target = p;
    }
    target
}

fn remove_thin_preceding_section(d: &mut Dom, target: usize) {
    let Some(prev) = prev_element(d, target) else {
        return;
    };
    if p_words(d, prev) >= 50 || sel!(CONTENT_ELEMENT_SELECTOR).first(d, prev).is_some() {
        return;
    }
    if prev_element(d, prev).is_some_and(|b| is_or_contains_heading(d, b)) {
        return;
    }
    d.remove(prev);
}

fn remove_hero_header(d: &mut Dom, main: usize, start: Option<usize>) {
    for time in by_tag(d, main, "time") {
        if !is_above(d, time, start) {
            continue;
        }
        let mut best = None;
        let mut current = d.parent(time);
        while let Some(c) = current.filter(|&c| c != main) {
            if sel!("h1, h2").first(d, c).is_some() && sel!("time").first(d, c).is_some() {
                let total = count_words(&trimmed_text(d, c));
                let mut kept: Vec<usize> = Vec::new();
                for el in sel!("h1, h2, h3, time, [aria-label]").all(d, c) {
                    if !kept.iter().any(|&k| d.contains(k, el)) {
                        kept.push(el);
                    }
                }
                let metadata: usize = kept.iter().map(|&k| p_words(d, k)).sum();
                if (total as i64 - metadata as i64) < 30 {
                    best = Some(c);
                } else {
                    break;
                }
            }
            current = d.parent(c);
        }
        if let Some(b) = best {
            d.remove(b);
            return;
        }
    }
}

fn is_breadcrumb_list(d: &Dom, list: usize) -> bool {
    let items = by_tag(d, list, "li");
    if items.len() < 2 || items.len() > 8 {
        return false;
    }
    let links = by_tag(d, list, "a");
    if links.is_empty()
        || links.len() >= items.len()
        || sel!("img, p, figure, blockquote").first(d, list).is_some()
    {
        return false;
    }
    if items.iter().any(|&i| p_words(d, i) > 8) {
        return false;
    }
    let mut crumb = false;
    let mut short = true;
    for &a in &links {
        let href = d.attr(a, "href").unwrap_or_default();
        if href.starts_with("http") || href.starts_with("//") {
            return false;
        }
        if href == "/" || test(re!(r"^\/[a-zA-Z0-9_-]+\/?$"), href) {
            crumb = true;
        }
        if words_of(trim(&text(d, a))).len() > 5 {
            short = false;
        }
    }
    crumb && short
}

/// A URL's `hostname` and `pathname` after `new URL(href, base)`; `None` when this port does not
/// resolve it (a fragment, an unusual URL), which callers read as the page itself.
fn url_parts(base: Option<&Base>, href: &str) -> Option<(String, String)> {
    let resolved = base?.resolve(href)?;
    // An opaque URL (mailto:, javascript:): no hostname, the rest is the pathname.
    if !resolved.contains("://")
        && let Some((_, rest)) = resolved.split_once(':')
    {
        return Some((
            String::new(),
            rest.split(['?', '#']).next().unwrap_or_default().to_owned(),
        ));
    }
    let host = crate::url::hostname(&resolved).unwrap_or_default();
    let after = resolved
        .split_once("://")
        .map(|(_, r)| r)
        .unwrap_or_default();
    let path = after.find('/').map_or("/", |i| &after[i..]);
    Some((
        host,
        path.split(['?', '#']).next().unwrap_or_default().to_owned(),
    ))
}

/// `removeByContentPattern`.
pub fn remove_by_content_pattern(
    d: &mut Dom,
    main: usize,
    url: &str,
    title: &str,
    description: &str,
) {
    let start = find_content_start(d, main, title);
    let pre = |d: &Dom, el: usize| is_above(d, el, start);
    let norm_title = normalize_text(title);
    let norm_desc = normalize_text(description);

    if let Some(list) = sel!("ul, ol").first(d, main)
        && is_breadcrumb_list(d, list)
    {
        let mut target = list;
        while let Some(p) = d
            .parent(target)
            .filter(|&p| p != main && d.element_children(p).len() == 1)
        {
            target = p;
        }
        d.remove(target);
    }

    if let Some(h1) = sel!("h1").first(d, main) {
        for link in sel!("a[href]").all(d, main) {
            if d.parent(link).is_none() || !is_node_before(d, link, h1) {
                continue;
            }
            if sel!("div").first(d, link).is_none()
                || sel!("img, picture, video").first(d, link).is_some()
            {
                continue;
            }
            let t = trimmed_text(d, link);
            if count_words(&t) > 25 || test(re!(r"[.!?]\s"), &t) {
                continue;
            }
            d.remove(link);
        }
    }

    remove_hero_header(d, main, start);

    for media in sel!("audio, video").all(d, main) {
        if d.parent(media).is_none() {
            continue;
        }
        if d.attr(media, "src").is_none_or(|s| s.is_empty())
            && sel!("source").first(d, media).is_none()
        {
            continue;
        }
        let mut container = media;
        while let Some(p) = d.parent(container).filter(|&p| p != main) {
            if count_words(&trimmed_text(d, p)) > 25 {
                break;
            }
            container = p;
        }
        let ct = trimmed_text(d, container);
        let listen = test(
            re!(
                r"\blisten\s+to\s+(?:this\s+)?(?:article|story|post|episode|podcast)\b",
                "i"
            ),
            &ct,
        );
        if listen || (pre(d, container) && count_words(&ct) <= 25) {
            d.remove(container);
        }
    }

    let content_text = text(d, main);
    let content = html_markdown::utf16::units(&content_text);
    let content_len = content.len() as i64;
    let base = Base::parse(url);
    let base = base.as_ref();
    let (page_host, page_path) = url_parts(base, url).unwrap_or_default();

    for list in sel!("ul, ol").all(d, main) {
        if d.parent(list).is_none() || sel!("#footnotes").closest(d, list).is_some() {
            continue;
        }
        let list_text = trimmed_text(d, list);
        let pos = index_of(&content, js_prefix(&list_text, 60));
        if pos < 0 || pos as f64 > content_len as f64 * 0.3 {
            continue;
        }
        let links = sel!("a[href]").all(d, list);
        if links.len() < 3 || sel!(CONTENT_ELEMENT_SELECTOR).first(d, list).is_some() {
            continue;
        }
        let mut anchors = 0;
        for &link in &links {
            let href = d.attr(link, "href").unwrap_or_default();
            if href.starts_with('#') {
                anchors += 1;
            } else if href.contains('#') {
                let (h, p) =
                    url_parts(base, href).unwrap_or((page_host.clone(), page_path.clone()));
                if p == page_path && h == page_host {
                    anchors += 1;
                }
            }
        }
        if anchors < 3 || (anchors as f64) / (links.len() as f64) < 0.8 {
            continue;
        }
        let mut target = list;
        while let Some(p) = d
            .parent(target)
            .filter(|&p| p != main && d.element_children(p).len() == 1)
        {
            target = p;
        }
        if let Some(prev) = prev_element(d, target)
            && is_heading(d, prev)
            && test(
                re!(
                    r"^(?:table of )?contents$|^on this page$|^in this (?:article|guide|post)$",
                    "i"
                ),
                &trimmed_text(d, prev),
            )
        {
            d.remove(prev);
        }
        let prev = prev_element(d, target);
        let next = next_element(d, target);
        d.remove(target);
        for s in [prev, next].into_iter().flatten() {
            if d.tag(s) == "hr" {
                d.remove(s);
            }
        }
        break;
    }

    let mut byline_found = false;
    let mut author_date_found = false;
    for el in sel!("p, span, div, time").all(d, main) {
        if d.parent(el).is_none() {
            continue;
        }
        let t = trimmed_text(d, el);
        let words = count_words(&t);
        if words > 15 || words == 0 || sel!("pre, code").closest(d, el).is_some() {
            continue;
        }
        let tag = d.tag(el).to_owned();
        let has_date = content_date(&t);
        if has_date && is_labeled_metadata(d, el, main) {
            continue;
        }
        if test(re!(r"^current time in$", "i"), &t) && index_of(&content, &t) <= 300 {
            let mut target = el;
            if let Some(p) = d.parent(target).filter(|&p| p != main) {
                target = p;
            }
            d.remove(target);
            continue;
        }
        if words == 1 && test(re!(r"^pinned$", "i"), &t) {
            d.remove(el);
            continue;
        }
        for normalized in [&norm_title, &norm_desc] {
            if !normalized.is_empty()
                && words >= 3
                && pre(d, el)
                && &normalize_text(&t) == normalized
            {
                d.remove(el);
                break;
            }
        }
        if d.parent(el).is_none() {
            continue;
        }
        let relative = test(
            re!(
                r"\b\d+\s+(?:second|minute|hour|day|week|month|year)s?\s+ago\b",
                "i"
            ),
            &t,
        );
        if (tag == "div" || tag == "p")
            && (1..=10).contains(&words)
            && (has_date || relative)
            && !metadata_label(&t)
            && !sentence_punct(&t)
            && pre(d, el)
            && !sel!("p, h1, h2, h3, h4, h5, h6")
                .all(d, el)
                .iter()
                .any(|&b| p_words(d, b) > 8)
        {
            d.remove(el);
            continue;
        }
        if tag == "div"
            && (1..=5).contains(&words)
            && !sentence_punct(&t)
            && pre(d, el)
            && sel!("img").first(d, el).is_some()
        {
            let links = sel!("a[href]").all(d, el);
            if !links.is_empty() {
                let link_len: usize = links.iter().map(|&a| js_len(&trimmed_text(d, a))).sum();
                if link_len as f64
                    / (match js_len(&t) {
                        0 => 1,
                        n => n,
                    }) as f64
                    >= 0.8
                {
                    d.remove(el);
                    continue;
                }
            }
        }
        if !byline_found
            && test(re!(r"^(?:posted\s+)?by\s+\S", "i"), &t)
            && words >= 2
            && !test(re!(r"[.!?]$"), &t)
            && pre(d, el)
        {
            let target = walk_up_to_wrapper(d, el, &t, main);
            d.remove(target);
            byline_found = true;
            continue;
        }
        let read_time = test(
            re!(
                r"\d+\s*min(?:ute)?s?\s+read\b|(?:read(?:ing)?\s+time)\s*:?\s*\d+\s*min(?:ute)?s?\b",
                "i"
            ),
            &t,
        );
        if read_time
            && (if has_date {
                sel!("p, div, section, article").first(d, el).is_none()
            } else {
                words <= 5 && pre(d, el)
            })
        {
            let mut cleaned = t.clone();
            for r in metadata_strip_base().iter().chain(read_time_strip()) {
                cleaned = strip_all(r, &cleaned);
            }
            if trim(&cleaned).is_empty() {
                let target = if has_date {
                    el
                } else {
                    walk_up_to_wrapper(d, el, &t, main)
                };
                d.remove(target);
                continue;
            }
        }
        if !author_date_found
            && (2..=10).contains(&words)
            && has_date
            && !metadata_label(&t)
            && pre(d, el)
        {
            let mut residual = t.clone();
            for r in metadata_strip_base().iter().chain(byline_strip()) {
                residual = strip_all(r, &residual);
            }
            let residual = trim(&residual);
            if !residual.is_empty() {
                let names = split(re!(r"\s+"), residual)
                    .into_iter()
                    .filter(|w| !w.is_empty())
                    .collect::<Vec<_>>();
                if (1..=4).contains(&names.len())
                    && names.iter().all(|w| test(re!(r"^\p{Lu}", "u"), w))
                {
                    let target = walk_up_to_wrapper(d, el, &t, main);
                    d.remove(target);
                    author_date_found = true;
                    continue;
                }
            }
        }
        if has_date && words <= 5 && pre(d, el) {
            let mut residual = t.clone();
            for r in metadata_strip_base() {
                residual = strip_all(r, &residual);
            }
            let residual = strip_all(re!(r"[,\s/\-]+"), &residual);
            if trim(&residual).is_empty() {
                let target = walk_up_to_wrapper(d, el, &t, main);
                d.remove(target);
                continue;
            }
        }
    }

    for time in by_tag(d, main, "time") {
        if d.parent(time).is_none() {
            continue;
        }
        let mut target = time;
        let mut target_text = trimmed_text(d, target);
        while let Some(p) = d.parent(target).filter(|&p| p != main) {
            let parent_text = trimmed_text(d, p);
            if d.tag(p) == "p" && parent_text == target_text {
                target = p;
                break;
            }
            if matches!(d.tag(p), "i" | "em" | "span" | "b" | "strong" | "small")
                && parent_text == target_text
            {
                target = p;
                target_text = parent_text;
                continue;
            }
            break;
        }
        let t = trimmed_text(d, target);
        if count_words(&t) > 10 {
            continue;
        }
        let pos = index_of(&content, &t);
        let from_end = content_len - (pos + js_len(&t) as i64);
        if pos > 200 && from_end > 200 {
            continue;
        }
        d.remove(target);
    }

    for list in sel!("ul, ol, dl").all(d, main) {
        if d.parent(list).is_none() || sel!("#footnotes").closest(d, list).is_some() {
            continue;
        }
        let dl = d.tag(list) == "dl";
        let items: Vec<usize> = d
            .element_children(list)
            .into_iter()
            .filter(|&c| d.tag(c) == if dl { "dd" } else { "li" })
            .collect();
        if items.len() < if dl { 1 } else { 2 } || items.len() > 8 {
            continue;
        }
        let list_text = trimmed_text(d, list);
        let pos = index_of(&content, &list_text);
        let from_end = content_len - (pos + js_len(&list_text) as i64);
        if pos > 500 && from_end > 500 {
            continue;
        }
        if let Some(prev) = prev_element(d, list)
            && (is_or_contains_heading(d, prev) || trimmed_text(d, prev).ends_with(':'))
        {
            continue;
        }
        let metadata = items.iter().all(|&i| {
            let t = trimmed_text(d, i);
            count_words(&t) <= 8 && !test(re!(r"[.!?]$"), &t)
        });
        if !metadata || count_words(&list_text) > 30 {
            continue;
        }
        let target = walk_up_to_wrapper(d, list, &list_text, main);
        d.remove(target);
    }

    if !page_path.is_empty() {
        let first_heading = sel!("h1, h2, h3").first(d, main);
        for el in sel!("div, span, p, a[href]").all(d, main) {
            if d.parent(el).is_none() {
                continue;
            }
            let t = trimmed_text(d, el);
            if count_words(&t) > 10 || sel!("p, div, section, article").first(d, el).is_some() {
                continue;
            }
            let is_link = sel!("a[href]").matches(d, el);
            if is_link
                && let Some(p) = d.parent(el).filter(|&p| p != main)
                && trimmed_text(d, p) != t
                && (sel!("p").closest(d, el).is_some()
                    || !first_heading.is_some_and(|h| is_node_before(d, el, h)))
            {
                continue;
            }
            let Some(link) = (if is_link {
                Some(el)
            } else {
                sel!("a[href]").first(d, el)
            }) else {
                continue;
            };
            let Some((_, link_path)) = url_parts(base, d.attr(link, "href").unwrap_or_default())
            else {
                continue;
            };
            let dir_end = link_path.rfind('/').map_or(link_path.len(), |i| i + 1);
            let link_dir = &link_path[..dir_end];
            let last = link_path.rsplit('/').next().unwrap_or_default();
            let parent_index =
                test(re!(r"^index\.(html?|php)$", "i"), last) && page_path.starts_with(link_dir);
            if link_path != "/"
                && link_path != page_path
                && (page_path.starts_with(link_path.as_str()) || parent_index)
            {
                d.remove(el);
            }
        }
    }

    let bare_host = |h: &str| h.strip_prefix("www.").unwrap_or(h).to_owned();
    if !page_host.is_empty() {
        let page_host = bare_host(&page_host);
        for heading in sel!("h2, h3, h4, h5, h6").all(d, main) {
            if d.parent(heading).is_none() {
                continue;
            }
            let Some(list) = next_element(d, heading).filter(|&l| matches!(d.tag(l), "ul" | "ol"))
            else {
                continue;
            };
            let items: Vec<usize> = d
                .element_children(list)
                .into_iter()
                .filter(|&c| d.tag(c) == "li")
                .collect();
            if items.len() < 2 {
                continue;
            }
            let mut trailing = false;
            let mut check = Some(list);
            while let Some(c) = check.filter(|&c| c != main) {
                let mut sibling = next_element(d, c);
                while let Some(s) = sibling {
                    if !trimmed_text(d, s).is_empty() {
                        trailing = true;
                        break;
                    }
                    sibling = next_element(d, s);
                }
                if trailing {
                    break;
                }
                check = d.parent(c);
            }
            if trailing {
                continue;
            }
            let mut external = true;
            'items: for &item in &items {
                let links = sel!("a[href]").all(d, item);
                if links.is_empty() {
                    external = false;
                    break;
                }
                let item_len = js_len(&trimmed_text(d, item));
                let mut link_len = 0;
                for &link in &links {
                    link_len += js_len(&trimmed_text(d, link));
                    let h = url_parts(base, d.attr(link, "href").unwrap_or_default())
                        .map_or_else(|| page_host.clone(), |(h, _)| bare_host(&h));
                    if h == page_host {
                        external = false;
                        break 'items;
                    }
                }
                if (link_len as f64) < item_len as f64 * 0.6 {
                    external = false;
                    break;
                }
            }
            if !external {
                continue;
            }
            d.remove(list);
            d.remove(heading);
        }
    }

    let mut last = d.element_children(main).last().copied();
    while let Some(l) = last.filter(|&l| matches!(d.tag(l), "hr" | "br")) {
        last = prev_element(d, l);
    }
    if let Some(l) = last.filter(|&l| matches!(d.tag(l), "section" | "div" | "aside")) {
        let mut paras = Vec::new();
        let mut non_para = false;
        for c in d.element_children(l) {
            if trimmed_text(d, c).is_empty() {
                continue;
            }
            if d.tag(c) == "p" {
                paras.push(c);
            } else if d.tag(c) != "br" {
                non_para = true;
                break;
            }
        }
        if paras.len() >= 2 && !non_para {
            let dense = paras.iter().all(|&p| {
                let t = html_markdown::js::collapse_spaces(&trimmed_text(d, p));
                let links = sel!("a[href]").all(d, p);
                if links.is_empty() {
                    return false;
                }
                let link_len: usize = links.iter().map(|&a| js_len(&trimmed_text(d, a))).sum();
                if link_len as f64
                    / (match js_len(&t) {
                        0 => 1,
                        n => n,
                    }) as f64
                    <= 0.6
                {
                    return false;
                }
                let mut rest = t.clone();
                for &a in &links {
                    let lt = trimmed_text(d, a);
                    if !lt.is_empty() {
                        rest = rest.replace(&lt, "");
                    }
                }
                !sentence_punct(&rest)
            });
            if dense {
                d.remove(l);
            }
        }
    }

    let total = p_words(d, main);
    if total > 300 {
        let mut trailing = Vec::new();
        let mut trailing_words = 0;
        let mut child = d.element_children(main).last().copied();
        while let Some(c) = child {
            if id(d, c) == "footnotes" {
                child = prev_element(d, c);
                continue;
            }
            if d.tag(c) == "hr" {
                trailing.push(c);
                break;
            }
            let svg: usize = by_tag(d, c, "svg").iter().map(|&s| p_words(d, s)).sum();
            let words = count_words(&trimmed_text(d, c)) as i64 - svg as i64;
            if words > 25 {
                break;
            }
            trailing_words += words;
            trailing.push(c);
            child = prev_element(d, c);
        }
        if !trailing.is_empty() && (trailing_words as f64) < total as f64 * 0.15 {
            let heading = trailing.iter().any(|&e| is_or_contains_heading(d, e));
            let content_el = trailing
                .iter()
                .any(|&e| sel!(CONTENT_ELEMENT_SELECTOR).first(d, e).is_some());
            let prose = trailing
                .iter()
                .filter(|&&e| d.tag(e) == "p" && p_words(d, e) > 5)
                .count();
            if heading && !content_el && prose < 2 {
                for e in trailing {
                    d.remove(e);
                }
            }
        }
    }

    let full = html_markdown::utf16::units(&text(d, main));
    for el in sel!("p, div, span, section").all(d, main) {
        if d.parent(el).is_none() || sel!("pre, code").closest(d, el).is_some() {
            continue;
        }
        let t = trimmed_text(d, el);
        let words = count_words(&t);
        if !(1..=50).contains(&words) {
            continue;
        }
        for r in boilerplate() {
            if !test(r, &t) {
                continue;
            }
            let mut target = el;
            while let Some(p) = d.parent(target).filter(|&p| p != main) {
                if next_element(d, target).is_some() {
                    break;
                }
                target = p;
            }
            if index_of(&full, &text(d, target)) < 200 {
                if target != el && next_element(d, el).is_none() {
                    d.remove(el);
                }
                continue;
            }
            remove_trailing_with_cascade(d, target, main);
            break;
        }
    }

    for heading in sel!("h2, h3, h4, h5, h6").all(d, main) {
        if d.parent(heading).is_none() {
            continue;
        }
        let ht = trimmed_text(d, heading);
        let cta = test(
            re!(
                r"^(?:subscribe|sign up|follow us|share this|stay (?:updated|connected)|join (?:us|our)|search (?:the |our )?(?:site|blog|archives?|newsroom|website|catalog|store|shop|database))$",
                "i"
            ),
            &ht,
        );
        let related = re!(
            r"^(?:related (?:posts?|articles?|content|stories|reads?|reading)|you (?:might|may|could) (?:also )?(?:like|enjoy|be interested in)|read (?:next|more|also)|further reading|see also|more (?:from .*|from|articles?|posts?|like this)|more to (?:read|explore)|explore more|about (?:the )?author|latest (?:news|events?|posts?|articles?|stories)(?:\s*[&+]\s*(?:news|events?|posts?|articles?|stories))?)$",
            "i"
        );
        if !cta && !test(related, &ht) {
            continue;
        }
        if index_of(&content, &ht) < 500 {
            continue;
        }
        let target = walk_up_isolated(d, heading, main);
        if has_following_prose(d, target) {
            if target == heading {
                continue;
            }
            d.remove(target);
            continue;
        }
        if target == heading {
            if !cta {
                continue;
            }
            remove_trailing_siblings(d, heading, true);
        } else {
            remove_thin_preceding_section(d, target);
            remove_trailing_with_cascade(d, target, main);
        }
        break;
    }

    for el in sel!("p").all(d, main) {
        if d.parent(el).is_none() {
            continue;
        }
        let t = trimmed_text(d, el);
        if !test(re!(r"^for more (?:on|about)\b", "i"), &t)
            || count_words(&t) > 20
            || sel!(CONTENT_ELEMENT_SELECTOR).first(d, el).is_some()
        {
            continue;
        }
        d.remove(el);
    }

    let content_words = count_words(&content_text);
    for el in sel!("div, ul, ol").all(d, main) {
        if d.parent(el).is_none() {
            continue;
        }
        let children = d.element_children(el);
        if children.len() < 2 || sel!("img, picture").all(d, el).len() < 2 {
            continue;
        }
        let cards = children
            .iter()
            .filter(|&&c| {
                sel!("img, picture").first(d, c).is_some()
                    && (sel!("h2, h3, h4").first(d, c).is_some()
                        || sel!("a[href]").first(d, c).is_some())
            })
            .count();
        if cards < 2 || (cards as f64) < children.len() as f64 * 0.7 {
            continue;
        }
        let first_all = trimmed_text(d, children[0]);
        let first = js_prefix(&first_all, 30);
        let follows = if js_len(first) >= 5 {
            index_of(&content, first) >= 500
        } else {
            children
                .iter()
                .all(|&c| sel!("a[href]").first(d, c).is_some())
                && preceding_prose_words(d, el, main) >= 100
        };
        if !follows {
            continue;
        }
        let grid = p_words(d, el);
        if content_words > 0 && grid as f64 / content_words as f64 > 0.3 {
            continue;
        }
        let target = walk_up_isolated(d, el, main);
        if target == el || p_words(d, target) > grid * 2 + 15 || has_following_prose(d, target) {
            continue;
        }
        remove_thin_preceding_section(d, target);
        remove_trailing_siblings(d, target, true);
        break;
    }

    for el in sel!("div, section, aside").all(d, main) {
        if d.parent(el).is_none()
            || sel!("pre, code").closest(d, el).is_some()
            || !is_newsletter_element(d, el, 60)
        {
            continue;
        }
        let words = count_words(&trimmed_text(d, el));
        let mut target = el;
        while let Some(p) = d.parent(target).filter(|&p| p != main) {
            if count_words(&trimmed_text(d, p)) > words * 2 + 15 {
                break;
            }
            target = p;
        }
        d.remove(target);
        break;
    }

    for el in sel!("ul").all(d, main) {
        if d.parent(el).is_none() || !is_newsletter_element(d, el, 30) {
            continue;
        }
        d.remove(el);
        break;
    }

    for el in sel!("div, section").all(d, main) {
        if d.parent(el).is_none() {
            continue;
        }
        let t = trimmed_text(d, el);
        let words = count_words(&t);
        if !(2..=40).contains(&words) {
            continue;
        }
        let pos = index_of(&content, js_prefix(&t, 60));
        if pos < 0 || content_len - (pos + js_len(&t) as i64) > 300 {
            continue;
        }
        let label = sel!("div, span, p, dt, dd, li")
            .all(d, el)
            .iter()
            .any(|&c| {
                test(
                    re!(
                        r"^(?:written by|(?:author|contact|reporter|correspondent)s?)$",
                        "i"
                    ),
                    &trimmed_text(d, c),
                )
            });
        if !label {
            continue;
        }
        let contact = test(re!(r"[\w.-]+@[\w.-]+\.\w+"), &t)
            || test(re!(r"\(?\d{3}\)?[\s.‑–-]?\d{3}[\s.‑–-]?\d{4}"), &t)
            || sel!(r#"a[href^="mailto:"]"#).first(d, el).is_some();
        if !contact {
            continue;
        }
        let target = walk_up_isolated(d, el, main);
        d.remove(target);
        break;
    }

    for el in sel!("p, span, div").all(d, main) {
        if d.parent(el).is_none()
            || !test(
                re!(r"^(?:share|follow|authors?|written\s+by)$", "i"),
                &trimmed_text(d, el),
            )
        {
            continue;
        }
        let mut container = el;
        while let Some(p) = d.parent(container).filter(|&p| p != main) {
            if count_words(&trimmed_text(d, p)) > 15 {
                break;
            }
            container = p;
        }
        if sel!(CONTENT_ELEMENT_NO_IMG_SELECTOR)
            .first(d, container)
            .is_some()
        {
            continue;
        }
        d.remove(container);
    }

    for el in sel!("a, p, div, span").all(d, main) {
        if d.parent(el).is_none() {
            continue;
        }
        let t = trimmed_text(d, el);
        if !test(
            re!(
                r"^\d+\s+(?:Likes?|Comments?|Shares?|Retweets?|Reposts?|Restacks?)$",
                "i"
            ),
            &t,
        ) {
            continue;
        }
        if d.tag(el) == "a" {
            if d.attr(el, "href").is_some_and(|h| !h.is_empty()) {
                continue;
            }
        } else {
            let pos = index_of(&content, &t);
            if content_len - (pos + js_len(&t) as i64) > 200 {
                continue;
            }
        }
        let target = walk_up_to_wrapper(d, el, &t, main);
        d.remove(target);
    }

    for el in sel!("div").all(d, main) {
        if d.parent(el).is_none() {
            continue;
        }
        let t = trimmed_text(d, el);
        let words = count_words(&t);
        if !(1..=10).contains(&words)
            || sentence_punct(&t)
            || sel!(CONTENT_ELEMENT_SELECTOR).first(d, el).is_some()
        {
            continue;
        }
        let pos = index_of(&content, &t);
        if pos < 0 || content_len - (pos + js_len(&t) as i64) > 300 {
            continue;
        }
        let links = sel!("a[href]").all(d, el);
        if links.is_empty() {
            continue;
        }
        let link_len: usize = links.iter().map(|&a| js_len(&trimmed_text(d, a))).sum();
        if (link_len as f64)
            / (match js_len(&t) {
                0 => 1,
                n => n,
            }) as f64
            >= 0.8
        {
            d.remove(el);
        }
    }
}

fn compile(patterns: &[(&str, &str)]) -> Vec<regress::Regex> {
    patterns
        .iter()
        .map(|(p, f)| regress::Regex::with_flags(p, *f).expect("pattern"))
        .collect()
}

const STRIP_BASE: &[(&str, &str)] = &[
    (
        r"\b(?:Jan(?:uary)?|Feb(?:ruary)?|Mar(?:ch)?|Apr(?:il)?|May|Jun(?:e)?|Jul(?:y)?|Aug(?:ust)?|Sep(?:t(?:ember)?)?|Oct(?:ober)?|Nov(?:ember)?|Dec(?:ember)?)\b",
        "i",
    ),
    (
        r"\b(?:Mon(?:day)?|Tue(?:s(?:day)?)?|Wed(?:nesday)?|Thu(?:rs(?:day)?)?|Fri(?:day)?|Sat(?:urday)?|Sun(?:day)?)\b",
        "i",
    ),
    (r"\b\d+(?:st|nd|rd|th)?\b", ""),
    (r"\d{4}[-/]\d{1,2}[-/]\d{1,2}", ""),
];

fn metadata_strip_base() -> &'static [regress::Regex] {
    static R: std::sync::OnceLock<Vec<regress::Regex>> = std::sync::OnceLock::new();
    R.get_or_init(|| compile(STRIP_BASE))
}

fn read_time_strip() -> &'static [regress::Regex] {
    static R: std::sync::OnceLock<Vec<regress::Regex>> = std::sync::OnceLock::new();
    R.get_or_init(|| {
        compile(&[
            (r"\bmin(?:ute)?s?\b", "i"),
            (r"\bread(?:ing)?\b", "i"),
            (r"\btime\b", "i"),
            (r"\bestimated\b", "i"),
            ("[/|\u{b7}\u{2022}\u{2014}\u{2013}\\-,:.\\s]+", ""),
        ])
    })
}

fn byline_strip() -> &'static [regress::Regex] {
    static R: std::sync::OnceLock<Vec<regress::Regex>> = std::sync::OnceLock::new();
    R.get_or_init(|| {
        compile(&[
            (r"\bby\b", "i"),
            ("[/|\u{b7}\u{2022}\u{2014}\u{2013}\\-,]+", ""),
        ])
    })
}

fn boilerplate() -> &'static [regress::Regex] {
    static R: std::sync::OnceLock<Vec<regress::Regex>> = std::sync::OnceLock::new();
    R.get_or_init(|| {
        compile(&[
            (r"^This (?:article|story|piece) (?:appeared|was published|originally appeared) in\b", "i"),
            (r"^A version of this (?:article|story) (?:appeared|was published) in\b", "i"),
            (r"^Originally (?:published|appeared) (?:in|on|at)\b", "i"),
            (r"^Any re-?use permitted\b", "i"),
            ("^\u{a9}\\s*(?:Copyright\\s+)?\\d{4}", "i"),
            (r"^Comments?$", "i"),
            (r"^Leave a (?:comment|reply)$", "i"),
            (r"^Loading\.{3}$", ""),
            (r"^Affiliate links\b.*\b(?:earn|commission)", "i"),
            (r"\bRead our Comment Policy\b", "i"),
            (r"^Thank you for (?:being part of|joining) our community\b", "i"),
        ])
    })
}
