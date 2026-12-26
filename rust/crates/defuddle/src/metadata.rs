//! metadata.ts `MetadataExtractor`: the page's title, description, author and published date as
//! Defuddle reads them from meta tags, schema.org data (schema.rs) and the document.

use html_markdown::css::Selector;
use html_markdown::dom::Dom;
use serde_json::Value;

use crate::schema::property;

use crate::constants::sel;
use crate::utils::{count_words, js_len, next_element, prev_element, re, test, trim, trimmed_text};

/// One `<meta>` with content, as `_collectMetaTags` keeps it.
pub struct MetaTag {
    pub name: Option<String>,
    pub property: Option<String>,
    pub content: String,
}

/// `_collectMetaTags`. Its `_decodeHTMLEntities` is linkedom's textarea round trip, which keeps
/// the text as it is.
pub fn collect_meta_tags(d: &Dom) -> Vec<MetaTag> {
    let mut out = Vec::new();
    for m in sel!("meta").all(d, 0) {
        let Some(content) = d.attr(m, "content").filter(|c| !c.is_empty()) else {
            continue;
        };
        out.push(MetaTag {
            name: d.attr(m, "name").map(str::to_owned),
            property: d.attr(m, "property").map(str::to_owned),
            content: content.to_owned(),
        });
    }
    out
}

pub struct Metadata {
    pub title: String,
    pub description: String,
    pub author: String,
    pub published: String,
    pub image: String,
}

/// `getMetaContents`.
fn contents<'a>(tags: &'a [MetaTag], attr: &str, value: &str) -> Vec<&'a str> {
    tags.iter()
        .filter(|t| {
            let v = if attr == "name" { &t.name } else { &t.property };
            v.as_deref()
                .is_some_and(|v| v.to_lowercase() == value.to_lowercase())
        })
        .map(|t| trim(&t.content))
        .collect()
}

/// `getMetaContent`.
fn content<'a>(tags: &'a [MetaTag], attr: &str, value: &str) -> &'a str {
    contents(tags, attr, value)
        .first()
        .copied()
        .unwrap_or_default()
}

/// `isPlaceholderValue`.
pub fn is_placeholder(s: &str) -> bool {
    s.contains(['{', '}']) || test(re!(r"^#[a-zA-Z]"), s) || !test(re!(r"[\p{L}\p{N}]", "u"), s)
}

/// `firstValid`.
fn first_valid(candidates: impl IntoIterator<Item = String>) -> String {
    candidates
        .into_iter()
        .find(|v| !v.is_empty() && !is_placeholder(v))
        .unwrap_or_default()
}

/// `MetadataExtractor.extract`.
pub fn extract(d: &Dom, schema: &[Value], tags: &[MetaTag], url: &str) -> Metadata {
    let domain = crate::url::hostname(url)
        .unwrap_or_default()
        .trim_start_matches("www.")
        .to_owned();
    let site_name = site_name(schema, tags);
    let headline = property(schema, "headline");
    let (title, _) = clean_title(
        &best_title(d, tags, &headline, &domain, &site_name),
        &site_name,
    );
    Metadata {
        title,
        description: first_valid([
            content(tags, "name", "description").to_owned(),
            content(tags, "property", "description").to_owned(),
            content(tags, "property", "og:description").to_owned(),
            property(schema, "description"),
            content(tags, "name", "twitter:description").to_owned(),
            content(tags, "name", "sailthru.description").to_owned(),
        ]),
        author: author(d, schema, tags),
        published: published(d, schema, tags, url),
        image: [
            content(tags, "property", "og:image").to_owned(),
            content(tags, "name", "twitter:image").to_owned(),
            property(schema, "image.url"),
            content(tags, "name", "sailthru.image.full").to_owned(),
        ]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or_default(),
    }
}

/// `getSiteName`.
fn site_name(schema: &[Value], tags: &[MetaTag]) -> String {
    let candidate = first_valid([
        property(schema, "publisher.name"),
        content(tags, "property", "og:site_name").to_owned(),
        content(tags, "name", "og:site_name").to_owned(),
        property(schema, "WebSite.name"),
        property(schema, "sourceOrganization.name"),
        content(tags, "name", "copyright").to_owned(),
        property(schema, "copyrightHolder.name"),
        property(schema, "isPartOf.name"),
        content(tags, "name", "application-name").to_owned(),
    ]);
    if count_words(&candidate) > 6 {
        return String::new();
    }
    candidate
}

fn alnum(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}

/// `getBestTitle`.
fn best_title(d: &Dom, tags: &[MetaTag], headline: &str, domain: &str, site: &str) -> String {
    let first_text = |s: &Selector| {
        s.first(d, 0)
            .map(|n| trimmed_text(d, n))
            .unwrap_or_default()
    };
    let candidates: Vec<String> = [
        content(tags, "property", "og:title").to_owned(),
        content(tags, "name", "twitter:title").to_owned(),
        headline.to_owned(),
        content(tags, "name", "title").to_owned(),
        content(tags, "name", "sailthru.title").to_owned(),
        first_text(sel!("title")),
        first_text(sel!("h1")),
    ]
    .into_iter()
    .filter(|c| !c.is_empty() && !is_placeholder(c))
    .collect();
    if candidates.is_empty() {
        return String::new();
    }
    let author = match content(tags, "property", "author") {
        "" => content(tags, "name", "author"),
        a => a,
    };
    let author = trim(author).to_lowercase();
    let site = trim(site).to_lowercase();
    let domain = match domain.rfind('.') {
        Some(i) if i + 1 < domain.len() => alnum(&domain[..i].to_lowercase()),
        _ => alnum(&domain.to_lowercase()),
    };
    let identifier = |c: &str| {
        let norm = trim(c).to_lowercase();
        (!author.is_empty() && norm == author)
            || (!site.is_empty() && norm == site)
            || (!domain.is_empty() && alnum(&norm) == domain)
    };
    candidates
        .iter()
        .find(|c| !identifier(c))
        .unwrap_or(&candidates[0])
        .clone()
}

/// `cleanTitle`: the title and the site name it found in it.
pub fn clean_title(title: &str, site: &str) -> (String, String) {
    if title.is_empty() {
        return (String::new(), String::new());
    }
    const SEPARATORS: &str = r"[|\-–\u2014/·]";
    if !site.is_empty() && site.to_lowercase() != title.to_lowercase() && count_words(site) <= 6 {
        let site_lower = site.to_lowercase();
        let escaped: String = site
            .chars()
            .flat_map(|c| {
                let special = ".*+?^$".contains(c) || "{}()|[]\\".contains(c);
                special.then_some('\\').into_iter().chain([c])
            })
            .collect();
        for pattern in [
            format!(r"\s*{SEPARATORS}\s*{escaped}\s*$"),
            format!(r"^\s*{escaped}\s*{SEPARATORS}\s*"),
        ] {
            if let Ok(r) = regress::Regex::with_flags(&pattern, "i")
                && let Some(m) = r.find(title)
            {
                let cut = format!("{}{}", &title[..m.start()], &title[m.end()..]);
                return (trim(&cut).to_owned(), site.to_owned());
            }
        }
        let all: Vec<(usize, usize)> = re!(r"\s+[|\-–\u2014/·]\s+", "g")
            .find_iter(title)
            .map(|m| (m.start(), m.end()))
            .collect();
        if let (Some(&(last_start, last_end)), Some(&(first_start, first_end))) =
            (all.last(), all.first())
        {
            let last_segment = trim(&title[last_end..]).to_lowercase();
            if !last_segment.is_empty() && site_lower.contains(&last_segment) {
                let mut cut = last_start;
                for &(s, e) in all[..all.len() - 1].iter().rev() {
                    if count_words(trim(&title[e..cut])) > 3 {
                        break;
                    }
                    cut = s;
                }
                return (trim(&title[..cut]).to_owned(), site.to_owned());
            }
            let prefix = trim(&title[..first_start]).to_lowercase();
            if !prefix.is_empty() && site_lower.contains(&prefix) {
                let mut cut = first_end;
                for &(s, e) in &all[1..] {
                    if count_words(trim(&title[cut..s])) > 3 {
                        break;
                    }
                    cut = e;
                }
                return (trim(&title[cut..]).to_owned(), site.to_owned());
            }
        }
    }
    let strong = separator_split(title, re!(r"\s+([|/·])\s+", "g"), false, |t, s| {
        s <= 3 && t >= 2 && t >= s * 2
    });
    if let Some(r) = strong {
        return r;
    }
    let dash = separator_split(title, re!(r"\s+[-–\u2014]\s+", "g"), true, |t, s| {
        s <= 2 && t >= 2 && t > s
    });
    if let Some(r) = dash {
        return r;
    }
    (trim(title).to_owned(), String::new())
}

/// `trySeparatorSplit`.
fn separator_split(
    title: &str,
    pattern: &regress::Regex,
    suffix_only: bool,
    guard: impl Fn(usize, usize) -> bool,
) -> Option<(String, String)> {
    let positions: Vec<(usize, usize)> = pattern
        .find_iter(title)
        .map(|m| (m.start(), m.end()))
        .collect();
    let &(ls, le) = positions.last()?;
    let (t, s) = (trim(&title[..ls]), trim(&title[le..]));
    if guard(count_words(t), count_words(s)) {
        return Some((t.to_owned(), s.to_owned()));
    }
    if !suffix_only {
        let (fs, fe) = positions[0];
        let (s, t) = (trim(&title[..fs]), trim(&title[fe..]));
        if guard(count_words(t), count_words(s)) {
            return Some((t.to_owned(), s.to_owned()));
        }
    }
    None
}

/// `text.replace(/\s+/g, ' ').trim()`.
fn squeeze(s: &str) -> String {
    trim(&html_markdown::js::collapse_spaces(s)).to_owned()
}

/// `getVisibleText`: text without script, style or noscript.
fn visible_text(d: &Dom, el: usize) -> String {
    fn walk(d: &Dom, n: usize, out: &mut String) {
        if d.is_text(n) {
            out.push_str(d.data(n));
        } else if !matches!(d.tag(n), "script" | "style" | "noscript") {
            for c in d.children(n) {
                walk(d, c, out);
            }
        }
    }
    let mut out = String::new();
    for c in d.children(el) {
        walk(d, c, &mut out);
    }
    squeeze(&out)
}

/// `cleanAuthorString`.
fn clean_author(s: &str) -> String {
    let s = re!(r"^by\s+", "i").replace(s, "");
    let s = re!(r"\(?\s*https?:\/\/\S+\s*\)?", "gi").replace_all(&s, "");
    let s = re!(r",?\s+and\s+", "gi").replace_all(&s, ", ");
    let s = re!(r"\s*[-–\u2014|]\s*$", "g").replace_all(&s, "");
    trim(&s).to_owned()
}

/// `getAuthor`; only whether there is one is read downstream, and the DOM-collected names, whose
/// order and dedupe this port does not settle, are not vouched for.
fn author(d: &Dom, schema: &[Value], tags: &[MetaTag]) -> String {
    let meta = first_valid(
        [
            content(tags, "name", "sailthru.author"),
            content(tags, "property", "article:author"),
            content(tags, "property", "author"),
            content(tags, "name", "author"),
            content(tags, "name", "byl"),
            content(tags, "name", "authorList"),
        ]
        .map(str::to_owned),
    );
    if !meta.is_empty() {
        let cleaned = clean_author(&meta);
        if !cleaned.is_empty() {
            return cleaned;
        }
    }
    // Research papers' citation authors, "Last, First" read as "First Last".
    let cites = |attr, name| -> Vec<&str> {
        contents(tags, attr, name)
            .into_iter()
            .filter(|s| !is_placeholder(s))
            .collect()
    };
    let mut cited = cites("name", "citation_author");
    if cited.is_empty() {
        cited = cites("property", "dc.creator");
    }
    if !cited.is_empty() {
        let names: Vec<String> = cited
            .into_iter()
            .map(|s| {
                let last = s
                    .match_indices(',')
                    .rfind(|(i, _)| s[i + 1..].starts_with(html_markdown::js::is_space));
                match last {
                    Some((i, _)) => {
                        let first =
                            &s[i + 1 + s[i + 1..].chars().next().map_or(0, char::len_utf8)..];
                        format!("{first} {}", &s[..i])
                    }
                    None => trim(s).to_owned(),
                }
            })
            .collect();
        return names.join(", ");
    }
    let mut names = property(schema, "author.name");
    if names.is_empty() {
        names = property(schema, "author.[].name");
    }
    let mut parts: Vec<String> = Vec::new();
    for part in names.split(',') {
        let p = trim(trim(part).trim_end_matches(',')).to_owned();
        if !p.is_empty() && !is_placeholder(&p) && !parts.contains(&p) {
            parts.push(p);
        }
    }
    if !parts.is_empty() {
        parts.truncate(10);
        return parts.join(", ");
    }
    let rel = sel!(r#"a[rel~="author"], address[rel~="author"]"#).all(d, 0);
    if !rel.is_empty() && rel.len() <= 3 {
        let mut names: Vec<String> = Vec::new();
        for el in rel {
            let t = visible_text(d, el);
            let lower = t.to_lowercase();
            if !t.is_empty()
                && js_len(&t) < 100
                && lower != "author"
                && lower != "authors"
                && !is_placeholder(&t)
                && !names.contains(&t)
            {
                names.push(t);
            }
        }
        if !names.is_empty() {
            return names.join(", ");
        }
    }
    let selectors: [(&Selector, Option<usize>); 4] = [
        (sel!(r#"[itemprop="author"]"#), None),
        (sel!(".author"), Some(3)),
        (sel!(r#"[href*="/author/"]"#), Some(3)),
        (sel!(".authors a"), Some(3)),
    ];
    let mut found: Vec<String> = Vec::new();
    for (s, max) in selectors {
        let matches = s.all(d, 0);
        if max.is_some_and(|m| matches.len() > m) {
            continue;
        }
        for el in matches {
            for part in author_name(d, el).split(',') {
                let name = squeeze(part);
                let name = trim(trim(&name).trim_end_matches(',')).to_owned();
                let lower = name.to_lowercase();
                if !name.is_empty()
                    && lower != "author"
                    && lower != "authors"
                    && !is_placeholder(&name)
                {
                    found.push(name);
                }
            }
        }
    }
    let mut unique: Vec<String> = Vec::new();
    for n in found {
        if !unique.contains(&n) {
            unique.push(n);
        }
    }
    if unique.len() > 1 {
        let all = unique.clone();
        unique.retain(|a| !all.iter().any(|b| b != a && a.contains(b.as_str())));
    }
    if !unique.is_empty() {
        unique.truncate(10);
        return unique.join(", ");
    }
    let Some(h1) = sel!("h1").first(d, 0) else {
        return String::new();
    };
    let mut sibling = next_element(d, h1);
    for _ in 0..3 {
        let Some(s) = sibling else { break };
        let text = trimmed_text(d, s);
        let date_child = sel!("p, time")
            .all(d, s)
            .iter()
            .any(|&k| !parse_date_text(&trimmed_text(d, k)).is_empty());
        if !parse_date_text(&text).is_empty() || date_child {
            // Exactly one link: its text; more mark a category or tag list.
            let links = sel!("a").all(d, s);
            if let [link] = links.as_slice() {
                let t = trimmed_text(d, *link).replace('\u{a0}', " ");
                let n = js_len(&t);
                if n > 0 && n < 100 && parse_date_text(&t).is_empty() {
                    return t;
                }
            }
            // A plain-text author in a non-date p of a short metadata block.
            if date_child && js_len(&text) < 300 {
                for p in sel!("p, time").all(d, s) {
                    if d.tag(p) != "p" {
                        continue;
                    }
                    let t = trimmed_text(d, p).replace('\u{a0}', " ");
                    let n = js_len(&t);
                    if n > 0 && n < 150 && parse_date_text(&t).is_empty() {
                        return t;
                    }
                }
            }
        }
        sibling = next_element(d, s);
    }
    let mut scope = Some(h1);
    for _ in 0..3 {
        let Some(sc) = scope else { break };
        for step in [
            prev_element as fn(&Dom, usize) -> Option<usize>,
            next_element,
        ] {
            let mut c = step(d, sc);
            for _ in 0..3 {
                let Some(x) = c else { break };
                if let Some(name) = byline(d, x) {
                    return name;
                }
                c = step(d, x);
            }
        }
        scope = d.parent(sc).filter(|&p| d.is_element(p));
    }
    String::new()
}

/// `extractByline`.
fn byline(d: &Dom, el: usize) -> Option<String> {
    let mut candidates = vec![el];
    candidates.extend(sel!("p, span, address").all(d, el));
    for c in candidates {
        let text = trimmed_text(d, c).replace('\u{a0}', " ");
        let n = js_len(&text);
        if n > 0
            && n < 50
            && let Some(m) = re!(r"^By\s+([A-Z].+)$", "i").find(&text)
        {
            return Some(trim(&text[m.group(1)?]).to_owned());
        }
    }
    None
}

/// `parseDateText`.
pub fn parse_date_text(text: &str) -> String {
    const MONTHS: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    let month = |m: &str| {
        let i = MONTHS
            .iter()
            .position(|x| *x == m.to_lowercase())
            .unwrap_or(0);
        format!("{:02}", i + 1)
    };
    let pad = |s: &str| {
        if s.len() == 1 {
            format!("0{s}")
        } else {
            s.to_owned()
        }
    };
    let day_first = re!(
        r"\b(\d{1,2})\s+(January|February|March|April|May|June|July|August|September|October|November|December)\s+(\d{4})\b",
        "i"
    );
    if let Some(m) = day_first.find(text) {
        let g = |i| &text[m.group(i).unwrap_or(0..0)];
        return format!("{}-{}-{}T00:00:00+00:00", g(3), month(g(2)), pad(g(1)));
    }
    let month_first = re!(
        r"\b(January|February|March|April|May|June|July|August|September|October|November|December)\s+(\d{1,2}),?\s+(\d{4})\b",
        "i"
    );
    if let Some(m) = month_first.find(text) {
        let g = |i| &text[m.group(i).unwrap_or(0..0)];
        return format!("{}-{}-{}T00:00:00+00:00", g(3), month(g(1)), pad(g(2)));
    }
    String::new()
}

/// `getPublished`.
fn published(d: &Dom, schema: &[Value], tags: &[MetaTag], url: &str) -> String {
    let early = first_valid([
        property(schema, "datePublished"),
        content(tags, "name", "publishDate").to_owned(),
        content(tags, "property", "article:published_time").to_owned(),
        sel!(r#"abbr[itemprop="datePublished"]"#)
            .first(d, 0)
            .and_then(|a| d.attr(a, "title"))
            .map(|t| trim(t).to_owned())
            .unwrap_or_default(),
        time_element(d, url),
        content(tags, "name", "sailthru.date").to_owned(),
    ]);
    if !early.is_empty() {
        return early;
    }
    let Some(h1) = sel!("h1").first(d, 0) else {
        return String::new();
    };
    let scan = |start: Option<usize>, forward: bool, children_only: bool| -> String {
        let mut s = start;
        for _ in 0..3 {
            let Some(x) = s else { break };
            for c in sel!("p, time").all(d, x) {
                let p = parse_date_text(&trimmed_text(d, c));
                if !p.is_empty() {
                    return p;
                }
            }
            if !children_only {
                let p = parse_date_text(&trimmed_text(d, x));
                if !p.is_empty() {
                    return p;
                }
            }
            s = if forward {
                next_element(d, x)
            } else {
                prev_element(d, x)
            };
        }
        String::new()
    };
    first_valid([
        scan(next_element(d, h1), true, false),
        scan(prev_element(d, h1), false, true),
    ])
}

/// `getTimeElement`: the first time not linked to another page of the site.
fn time_element(d: &Dom, url: &str) -> String {
    for t in sel!("time").all(d, 0) {
        if linked_to_other_page(d, t, url) {
            continue;
        }
        let c = match d.attr(t, "datetime").map(trim).filter(|s| !s.is_empty()) {
            Some(v) => v.to_owned(),
            None => trimmed_text(d, t),
        };
        if !c.is_empty() {
            return c;
        }
    }
    String::new()
}

/// `isLinkedToOtherPage`: inside a link to another path of the same origin.
fn linked_to_other_page(d: &Dom, el: usize, url: &str) -> bool {
    let Some(a) = sel!("a[href]").closest(d, el) else {
        return false;
    };
    let href = trim(d.attr(a, "href").unwrap_or_default());
    if href.is_empty() || href.starts_with('#') {
        return false;
    }
    let Some(target) = html_markdown::url::Base::parse(url).and_then(|b| b.resolve(href)) else {
        return false;
    };
    // (origin, pathname without trailing slashes).
    let parts = |u: &str| -> Option<(String, String)> {
        let (scheme, rest) = u.split_once("://")?;
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let path = rest[end..].split(['?', '#']).next().unwrap_or_default();
        Some((
            format!("{scheme}://{}", &rest[..end]),
            path.trim_end_matches('/').to_owned(),
        ))
    };
    match (parts(&target), parts(url)) {
        (Some((to, tp)), Some((co, cp))) => to == co && tp != cp,
        _ => false,
    }
}

/// `getAuthorName`: a short child's text over the whole, which may join a name, role and bio.
fn author_name(d: &Dom, el: usize) -> String {
    let text = visible_text(d, el);
    if text.is_empty() {
        return String::new();
    }
    for child in sel!("span, a, p").all(d, el) {
        if d.closest(child, |x| {
            matches!(d.tag(x), "script" | "style" | "noscript")
        })
        .is_some()
        {
            continue;
        }
        let t = visible_text(d, child);
        if (2..=50).contains(&js_len(&t)) && t != text {
            return t;
        }
    }
    if js_len(&text) <= 100 {
        text
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use crate::defuddle::Defuddle;

    fn author(body: &str) -> String {
        let html = format!(
            "<!DOCTYPE html><html><head><title>Copper</title></head><body><article><h1>Copper</h1>{body}<p>words</p></article></body></html>"
        );
        Defuddle::new(&html, "https://example.org/a")
            .metadata
            .author
    }

    #[test]
    fn reads_the_author_beside_a_dated_heading() {
        assert_eq!(
            author("<div><a href=\"/u\">Ada Quartz</a> March 3, 2024</div>"),
            "Ada Quartz"
        );
        assert_eq!(
            author("<div><p>Ada Quartz</p><p>March 3, 2024</p></div>"),
            "Ada Quartz"
        );
        assert_eq!(
            author("<div><a href=\"/a\">x</a><a href=\"/b\">y</a> March 3, 2024</div>"),
            ""
        );
    }
}
