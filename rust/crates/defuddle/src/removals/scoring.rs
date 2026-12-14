//! removals/scoring.ts `ContentScorer`: how much an element reads as content, and the removal of
//! blocks that read as navigation.

use html_markdown::dom::Dom;

use crate::constants::{
    BLOCK_ELEMENTS_SELECTOR, FOOTNOTE_INLINE_REFERENCES, FOOTNOTE_LIST_SELECTORS, sel,
};
use crate::utils::{by_tag, class_name, count_words, id, js_len, parse_int, re, test, text, trim};

const CONTENT_INDICATORS: &[&str] = &[
    "admonition",
    "article",
    "content",
    "entry",
    "image",
    "img",
    "font",
    "figure",
    "figcaption",
    "pre",
    "main",
    "post",
    "story",
    "table",
];

const NON_CONTENT_PATTERNS: &[&str] = &[
    "advert",
    "ad-",
    "ads",
    "banner",
    "cookie",
    "copyright",
    "footer",
    "header",
    "homepage",
    "menu",
    "nav",
    "newsletter",
    "popular",
    "privacy",
    "recommended",
    "related",
    "rights",
    "share",
    "sidebar",
    "social",
    "sponsored",
    "subscribe",
    "terms",
    "trending",
    "widget",
];

/// `navigationIndicatorRegexes`, one per indicator.
fn navigation_indicators() -> &'static [regress::Regex] {
    static RES: std::sync::OnceLock<Vec<regress::Regex>> = std::sync::OnceLock::new();
    RES.get_or_init(|| {
        [
            "advertisement",
            "all rights reserved",
            "banner",
            "cookie",
            "comments",
            "copyright",
            "follow me",
            "follow us",
            "footer",
            "header",
            "homepage",
            "login",
            "menu",
            "more articles",
            "more like this",
            "most read",
            "nav",
            "navigation",
            "newsletter",
            "popular",
            "privacy",
            "recommended",
            "register",
            "related",
            "responses",
            "share",
            "sidebar",
            "sign in",
            "sign up",
            "signup",
            "social",
            "sponsored",
            "subscribe",
            "terms",
            "trending",
        ]
        .iter()
        .map(|i| regress::Regex::new(&format!(r"\b{}\b", i.replace(' ', r"\s+"))).expect("pattern"))
        .collect()
    })
}

fn navigation_heading(text: &str) -> bool {
    test(
        re!(
            r"advertisement|all\s+rights\s+reserved|banner|cookie|comments|copyright|follow\s+me|follow\s+us|footer|header|homepage|login|menu|more\s+articles|more\s+like\s+this|most\s+read|nav|navigation|newsletter|popular|privacy|recommended|register|related|responses|share|sidebar|sign\s+in|sign\s+up|signup|social|sponsored|subscribe|terms|trending",
            "i"
        ),
        text,
    )
}

fn social_profile(href: &str) -> bool {
    test(
        re!(
            r"\b(linkedin\.com\/(in|company)\/|twitter\.com\/(?!intent\b)\w|x\.com\/(?!intent\b)\w|facebook\.com\/(?!share\b)\w|instagram\.com\/\w|threads\.net\/\w|mastodon\.\w)",
            "i"
        ),
        href,
    )
}

fn link_text_length(d: &Dom, el: usize) -> usize {
    by_tag(d, el, "a")
        .iter()
        .map(|&a| js_len(&text(d, a)))
        .sum()
}

/// `scoreElement`.
pub fn score_element(d: &Dom, el: usize) -> f64 {
    let t = text(d, el);
    let words = count_words(&t);
    let mut score = words as f64;
    score += (by_tag(d, el, "p").len() * 10) as f64;
    score += t.matches(',').count() as f64;
    let images = by_tag(d, el, "img").len();
    score -= images as f64 / (if words == 0 { 1 } else { words }) as f64 * 3.0;
    let style = d.attr(el, "style").unwrap_or_default();
    if style.contains("float: right")
        || style.contains("text-align: right")
        || d.attr(el, "align") == Some("right")
    {
        score += 5.0;
    }
    let date = re!(
        r"\b(?:(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*\s+\d{1,2},?\s+\d{4}|\d{1,2}(?:st|nd|rd|th)?\s+(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*,?\s+\d{4})\b",
        "i"
    );
    if test(date, &t) {
        score += 10.0;
    }
    if test(re!(r"\b(?:by|written by|author:)\s+[A-Za-z\s]+\b", "i"), &t) {
        score += 10.0;
    }
    let class = class_name(d, el).to_lowercase();
    if class.contains("content") || class.contains("article") || class.contains("post") {
        score += 15.0;
    }
    if sel!(FOOTNOTE_INLINE_REFERENCES).first(d, el).is_some() {
        score += 10.0;
    }
    if sel!(FOOTNOTE_LIST_SELECTORS).first(d, el).is_some() {
        score += 10.0;
    }
    score -= (by_tag(d, el, "table").len() * 5) as f64;
    if d.tag(el) == "td"
        && let Some(table) = d.closest(el, |x| d.tag(x) == "table")
    {
        let width = parse_int(d.attr(table, "width").unwrap_or("0"));
        let tclass = class_name(d, table).to_lowercase();
        let layout = width.is_some_and(|w| w > 400.0)
            || d.attr(table, "align") == Some("center")
            || tclass.contains("content")
            || tclass.contains("article");
        if layout {
            let cells = by_tag(d, table, "td");
            let index = cells.iter().position(|&c| c == el);
            if index.is_some_and(|i| i > 0 && i < cells.len() - 1) {
                score += 10.0;
            }
        }
    }
    let text_length = match js_len(&t) {
        0 => 1,
        n => n,
    };
    let density = (link_text_length(d, el) as f64 / text_length as f64).min(0.5);
    score * (1.0 - density)
}

/// `findBestElement`.
pub fn find_best_element(d: &Dom, elements: &[usize], min_score: f64) -> Option<usize> {
    let mut best = None;
    let mut best_score = 0.0;
    for &el in elements {
        let s = score_element(d, el);
        if s > best_score {
            best_score = s;
            best = Some(el);
        }
    }
    best.filter(|_| best_score > min_score)
}

/// `scoreAndRemove` over the clone `root`.
pub fn score_and_remove(d: &mut Dom, root: usize, main: usize) {
    let mut remove = Vec::new();
    for el in sel!(BLOCK_ELEMENTS_SELECTOR).all(d, root) {
        if d.contains(el, main) || d.closest(el, |x| d.tag(x) == "pre").is_some() {
            continue;
        }
        if sel!("[data-defuddle]").closest(d, el).is_some()
            || d.closest(el, |x| matches!(d.tag(x), "td" | "th")).is_some()
        {
            continue;
        }
        if is_likely_content(d, el) {
            continue;
        }
        if score_non_content_block(d, el) < 0.0 {
            remove.push(el);
        }
    }
    for el in remove {
        d.remove(el);
    }
}

/// `isLikelyContent`.
fn is_likely_content(d: &Dom, el: usize) -> bool {
    if d.attr(el, "role")
        .is_some_and(|r| ["article", "main", "contentinfo"].contains(&r))
    {
        return true;
    }
    let class = class_name(d, el).to_lowercase();
    let idl = id(d, el).to_lowercase();
    if CONTENT_INDICATORS
        .iter()
        .any(|i| class.contains(i) || idl.contains(i))
    {
        return true;
    }
    if sel!("pre, table, figure, picture").first(d, el).is_some() {
        return true;
    }
    let t = text(d, el);
    let words = count_words(&t);
    if let Some(h) = sel!("h1, h2, h3, h4, h5, h6").first(d, el) {
        let ht = text(d, h);
        let ht = trim(&ht);
        if !ht.is_empty() && ht == trim(&t) {
            let lower = ht.to_lowercase();
            let toc = re!(
                r"^(?:table of )?contents$|^on this page$|^in this (?:article|guide|post)$",
                "i"
            );
            if !navigation_heading(&lower) && !test(toc, &lower) {
                return true;
            }
        }
    }
    if words < 1000 {
        let nav = sel!("h1, h2, h3, h4, h5, h6")
            .all(d, el)
            .iter()
            .any(|&h| navigation_heading(trim(&text(d, h).to_lowercase())));
        if nav {
            if words < 200 {
                return false;
            }
            let links = by_tag(d, el, "a").len();
            if links as f64 / (if words == 0 { 1 } else { words }) as f64 > 0.2 {
                return false;
            }
        }
    }
    if is_card_grid(d, el, words) {
        return false;
    }
    if words < 80
        && by_tag(d, el, "a")
            .iter()
            .any(|&a| social_profile(&d.attr(a, "href").unwrap_or_default().to_lowercase()))
    {
        return false;
    }
    let blocks = by_tag(d, el, "p").len() + by_tag(d, el, "li").len();
    if (words > 50 && blocks > 1) || words > 100 || (words > 30 && blocks > 0) {
        return true;
    }
    if words >= 10 && test(re!(r"[.?!]"), &t) {
        let links = by_tag(d, el, "a").len();
        if (links as f64) / (words as f64) < 0.1 {
            return true;
        }
    }
    false
}

/// `scoreNonContentBlock`.
fn score_non_content_block(d: &Dom, el: usize) -> f64 {
    let list = sel!(FOOTNOTE_LIST_SELECTORS);
    if list.matches(d, el) || list.first(d, el).is_some() || list.closest(d, el).is_some() {
        return 0.0;
    }
    let t = text(d, el);
    let words = count_words(&t);
    if words < 3 {
        return 0.0;
    }
    let mut score = t.matches(',').count() as f64;
    let lower = t.to_lowercase();
    score -= (navigation_indicators()
        .iter()
        .filter(|r| test(r, &lower))
        .count()
        * 10) as f64;
    let links = by_tag(d, el, "a");
    if links.len() as f64 / words as f64 > 0.5 {
        score -= 15.0;
    }
    if links.len() > 1 && words < 80 {
        let total = js_len(&t);
        if total > 0 && link_text_length(d, el) as f64 / total as f64 > 0.8 {
            score -= 15.0;
        }
    }
    let lists = by_tag(d, el, "ul").len() + by_tag(d, el, "ol").len();
    if lists > 0 && links.len() > lists * 3 {
        score -= 10.0;
    }
    if words < 80
        && links
            .iter()
            .any(|&a| social_profile(&d.attr(a, "href").unwrap_or_default().to_lowercase()))
    {
        score -= 15.0;
    }
    if words < 15
        && test(re!(r"\bBy\s+[A-Z]"), &t)
        && test(
            re!(
                r"(?:(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*\s+\d{1,2}|\d{1,2}(?:st|nd|rd|th)?\s+(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*)",
                "i"
            ),
            &t,
        )
    {
        score -= 10.0;
    }
    if is_card_grid(d, el, words) {
        score -= 15.0;
    }
    let class = class_name(d, el).to_lowercase();
    let idl = id(d, el).to_lowercase();
    for p in NON_CONTENT_PATTERNS {
        if class.contains(p) || idl.contains(p) {
            score -= 8.0;
        }
    }
    score
}

/// `isCardGrid`.
fn is_card_grid(d: &Dom, el: usize, words: usize) -> bool {
    if !(3..500).contains(&words) {
        return false;
    }
    let headings = sel!("h2, h3, h4").all(d, el);
    if headings.len() < 3 || sel!("img").all(d, el).len() < 2 {
        return false;
    }
    let heading_words: usize = headings.iter().map(|&h| count_words(&text(d, h))).sum();
    ((words as f64 - heading_words as f64) / headings.len() as f64) < 20.0
}
