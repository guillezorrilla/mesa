//! defuddle.ts `Defuddle`: the page's metadata, then its main content found and cleaned.

use html_markdown::dom::{BODY, Dom};
use html_markdown::url::Base;

use crate::constants::{ENTRY_POINT_ELEMENTS, HIDDEN_EXACT_SKIP_SELECTOR, sel};
use crate::images;
use crate::metadata::{MetaTag, Metadata};
use crate::removals::{content_patterns, hidden, metadata_block, scoring, selectors, small_images};
use crate::utils::{
    by_tag, class_name, count_words, id, js_len, parse_int, re, replace_all, split, text,
};

pub struct Defuddle {
    pub doc: Dom,
    pub url: String,
    pub meta_tags: Vec<MetaTag>,
    pub metadata: Metadata,
    /// `getSchemaOrgData()`.
    pub schema: Vec<serde_json::Value>,
    small_images: Option<std::collections::HashSet<String>>,
    /// GitHubExtractor takes the page (extractor-registry.ts `findExtractor`).
    github: bool,
}

impl Defuddle {
    /// `new Defuddle(parseHTML(html).document, { url })` up to the metadata `parseInternal` reads
    /// first; `Err` names what the port does not vouch for.
    pub fn new(html: &str, url: &str) -> Result<Defuddle, &'static str> {
        let doc = html_markdown::parse::parse_document(html)
            .ok_or("markup linkedom's parse was not ported for")?;
        let domain = crate::url::hostname(url).ok_or("a page URL whose host is not read")?;
        let schema = crate::schema::extract(&doc)?;
        let github = crate::extractor_registry::unclaimed(&doc, url, &domain)?;
        if sel!("body base").first(&doc, 0).is_some() {
            return Err("a <base> in the body, which Defuddle reads before its steps");
        }
        let mut doc = doc;
        // parse() first: _normalizeAttributes, then _resolveNoscriptImages, on the page itself.
        normalize_attributes(&mut doc);
        images::resolve_noscript_images(&mut doc)?;
        // A template's own content, and the comments that close a streamed boundary, are what
        // the parse here does not keep.
        if sel!("template")
            .all(&doc, 0)
            .iter()
            .any(|&t| doc.first_child(t).is_some())
        {
            return Err("a template with content, which linkedom keeps apart");
        }
        if html.contains("<!--/$") {
            return Err("a streamed React boundary's end marker, a comment the parse drops");
        }
        let meta_tags = crate::metadata::collect_meta_tags(&doc);
        let metadata = crate::metadata::extract(&doc, &schema, &meta_tags, url)?;
        Ok(Defuddle {
            doc,
            schema,
            url: url.to_owned(),
            meta_tags,
            metadata,
            small_images: None,
            github,
        })
    }
}

/// `resolveStreamedContent`: each `$RC("B:n","S:n")` swap. With no `<!--/$-->` marker (Defuddle::new
/// settled there is none), Defuddle drops everything after the template and skips the swap.
fn resolve_streamed_content(d: &mut Dom) {
    let mut swaps = Vec::new();
    for s in sel!("script").all(d, 0) {
        let text = d.text_content(s);
        if !text.contains("$RC(") {
            continue;
        }
        for m in re!(r#"\$RC\("(B:\d+)","(S:\d+)"\)"#).find_iter(&text) {
            let group = |i| m.group(i).map(|g| text[g].to_owned()).unwrap_or_default();
            swaps.push((group(1), group(2)));
        }
    }
    let by_id = |d: &Dom, id: &str| {
        std::iter::once(0)
            .chain(d.descendants(0))
            .find(|&e| d.is_element(e) && d.attr(e, "id") == Some(id))
    };
    for (template, content) in swaps {
        let (Some(template), Some(_)) = (by_id(d, &template), by_id(d, &content)) else {
            continue;
        };
        if d.parent(template).is_none() {
            continue;
        }
        while let Some(next) = d.next_sibling(template) {
            d.remove(next);
        }
    }
}

/// `_normalizeAttributes`: React's `srcSet` on an img or source renamed `srcset`.
fn normalize_attributes(d: &mut Dom) {
    for el in sel!("img, source").all(d, BODY) {
        if let Some(v) = d.attr(el, "srcSet").map(str::to_owned) {
            d.remove_attr(el, "srcSet");
            d.set_attr(el, "srcset", &v);
        }
    }
}

/// `document.querySelectorAll(selector)`: the html element too.
pub fn select_document(d: &Dom, selector: &html_markdown::css::Selector) -> Vec<usize> {
    let mut out = Vec::new();
    if selector.matches(d, 0) {
        out.push(0);
    }
    out.extend(selector.all(d, 0));
    out
}

/// `findMainContent` over the clone `d`.
pub fn find_main_content(d: &Dom) -> Option<usize> {
    struct Candidate {
        el: usize,
        score: f64,
        index: usize,
    }
    let mut candidates = Vec::new();
    for (index, s) in ENTRY_POINT_ELEMENTS.iter().enumerate() {
        let selector = html_markdown::css::parse(s).expect("an entry point selector");
        for el in select_document(d, &selector) {
            let score =
                ((ENTRY_POINT_ELEMENTS.len() - index) * 40) as f64 + scoring::score_element(d, el);
            candidates.push(Candidate { el, score, index });
        }
    }
    if candidates.is_empty() {
        return find_content_by_scoring(d);
    }
    // Array.prototype.sort is stable.
    candidates.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    if candidates.len() == 1
        && d.tag(candidates[0].el) == "body"
        && let Some(t) = find_table_based_content(d)
    {
        return Some(t);
    }
    let top = &candidates[0];
    let mut best = top;
    for child in &candidates[1..] {
        let words = count_words(&text(d, child.el));
        if child.index < best.index && d.contains(best.el, child.el) && words > 50 {
            let siblings = candidates
                .iter()
                .filter(|c| c.index == child.index && d.contains(top.el, c.el))
                .take(2)
                .count();
            if siblings > 1 {
                continue;
            }
            best = child;
        }
    }
    Some(best.el)
}

/// `findTableBasedContent`.
fn find_table_based_content(d: &Dom) -> Option<usize> {
    let tables = by_tag(d, 0, "table");
    let layout = tables.iter().any(|&t| {
        let class = class_name(d, t).to_lowercase();
        parse_int(d.attr(t, "width").unwrap_or("0")).is_some_and(|w| w > 400.0)
            || d.attr(t, "align") == Some("center")
            || class.contains("content")
            || class.contains("article")
            || by_tag(d, t, "tr").iter().any(|&row| {
                let cells: Vec<usize> = d
                    .element_children(row)
                    .into_iter()
                    .filter(|&c| d.tag(c) == "td")
                    .collect();
                cells.len() >= 2 && cells.iter().any(|&c| d.attr(c, "width").is_some())
            })
    });
    if !layout {
        return None;
    }
    let cells = by_tag(d, 0, "td");
    let best = scoring::find_best_element(d, &cells, 50.0)?;
    if count_words(&text(d, best)) * 2 < count_words(&text(d, BODY)) {
        return None;
    }
    Some(best)
}

/// `findContentByScoring`.
fn find_content_by_scoring(d: &Dom) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for el in select_document(d, sel!(crate::constants::BLOCK_ELEMENTS_SELECTOR)) {
        let s = scoring::score_element(d, el);
        if s > 0.0 && best.is_none_or(|(b, _)| s > b) {
            best = Some((s, el));
        }
    }
    best.map(|(_, el)| el)
}

/// `getElementSelector`.
pub fn element_selector(d: &Dom, el: usize) -> String {
    let mut parts = Vec::new();
    let mut current = Some(el);
    while let Some(c) = current.filter(|&c| c != 0) {
        let mut s = d.tag(c).to_owned();
        if !id(d, c).is_empty() {
            s.push('#');
            s.push_str(id(d, c));
        } else if !html_markdown::js::trim(class_name(d, c)).is_empty() {
            let safe: Vec<&str> = html_markdown::js::trim(class_name(d, c))
                .split(html_markdown::js::is_space)
                .filter(|x| {
                    !x.is_empty() && !x.contains([':', '[', ']', '(', ')', '#', '>', '~', '+', ','])
                })
                .collect();
            if !safe.is_empty() {
                s.push('.');
                s.push_str(&safe.join("."));
            }
        }
        parts.insert(0, s);
        current = d.parent(c);
    }
    parts.join(" > ")
}

/// parseInternal's options, as `parse` and its retries set them.
#[derive(Clone)]
pub struct Options {
    pub remove_exact_selectors: bool,
    pub remove_partial_selectors: bool,
    pub remove_hidden_elements: bool,
    pub remove_low_scoring: bool,
    pub remove_small_images: bool,
    pub remove_content_patterns: bool,
    pub standardize: bool,
    pub content_selector: Option<String>,
}

impl Options {
    pub fn new(standardize: bool) -> Options {
        Options {
            remove_exact_selectors: true,
            remove_partial_selectors: true,
            remove_hidden_elements: true,
            remove_low_scoring: true,
            remove_small_images: true,
            remove_content_patterns: true,
            standardize,
            content_selector: None,
        }
    }

    /// html-markdown.ts `FAITHFUL`: every part kept, only the standardizing on.
    pub fn faithful() -> Options {
        Options {
            remove_exact_selectors: false,
            remove_partial_selectors: false,
            remove_hidden_elements: false,
            remove_low_scoring: false,
            remove_small_images: false,
            remove_content_patterns: false,
            standardize: true,
            content_selector: Some("body".into()),
        }
    }
}

/// The two fields of Defuddle's response this port fills: `content` and `wordCount`.
pub struct Parsed {
    pub content: String,
    pub word_count: usize,
}

impl Defuddle {
    /// `parse()` with Defuddle's default options, standardize as given.
    pub fn parse(&mut self, standardize: bool) -> Result<Parsed, &'static str> {
        self.parse_with(Options::new(standardize))
    }

    /// `parse()` with `base` as the instance's options: parseInternal, then its retries when the
    /// content is thin, each overriding some of them.
    pub fn parse_with(&mut self, base: Options) -> Result<Parsed, &'static str> {
        let mut result = self.parse_internal(&base)?;
        if result.word_count < 200 {
            let retry = self.parse_internal(&Options {
                remove_partial_selectors: false,
                ..base.clone()
            })?;
            if retry.word_count > result.word_count * 2 {
                result = retry;
            }
        }
        if result.word_count < 50 {
            let hidden = self.parse_internal(&Options {
                remove_hidden_elements: false,
                ..base.clone()
            })?;
            if hidden.word_count > result.word_count * 2 {
                result = hidden;
            }
            if let Some(selector) = self.largest_hidden_content_selector() {
                let retry = self.parse_internal(&Options {
                    remove_hidden_elements: false,
                    remove_partial_selectors: false,
                    content_selector: Some(selector),
                    ..base.clone()
                })?;
                if retry.word_count > result.word_count
                    || (retry.word_count as f64 > (20f64).max(result.word_count as f64 * 0.7)
                        && js_len(&retry.content) < js_len(&result.content))
                {
                    result = retry;
                }
            }
        }
        if result.word_count < 50 {
            let index = self.parse_internal(&Options {
                remove_low_scoring: false,
                remove_partial_selectors: false,
                remove_content_patterns: false,
                ..base.clone()
            })?;
            if index.word_count > result.word_count {
                result = index;
            }
        }
        let text = crate::schema::text(&serde_json::Value::Array(self.schema.clone()), 0);
        if !text.is_empty() && count_html_words(&text) as f64 > result.word_count as f64 * 1.5 {
            // A sanitized clone, so the element found is read without what _stripUnsafeElements
            // takes out.
            let mut safe = self.doc.clone();
            strip_unsafe_elements(&mut safe, BODY);
            match Self::find_element_by_schema_text(&safe, &text) {
                Some(best) => {
                    let selector = element_selector(&safe, best);
                    let live = std::mem::replace(&mut self.doc, safe);
                    let retry = self.parse_internal(&Options {
                        content_selector: Some(selector),
                        ..base.clone()
                    });
                    self.doc = live;
                    result = retry?;
                }
                None => {
                    // _sanitizeExtractorHtml of plain text: the text as it is.
                    if text.contains(['<', '>', '&']) {
                        return Err("schema.org markup Defuddle uses as the content");
                    }
                    result.word_count = count_html_words(&text);
                    result.content = text;
                }
            }
        }
        Ok(result)
    }

    /// `_findElementBySchemaText`: the smallest element holding the text's first 100 characters with
    /// at least 80% of its words.
    fn find_element_by_schema_text(d: &Dom, schema_text: &str) -> Option<usize> {
        let first = split(re!(r"\n\s*\n"), schema_text)
            .first()
            .map(|p| html_markdown::js::trim(p).to_owned())
            .unwrap_or_default();
        let units = html_markdown::utf16::units(&first);
        let phrase = html_markdown::utf16::slice(&units, 0, units.len().min(100));
        let phrase = html_markdown::js::trim(&phrase).to_owned();
        if phrase.is_empty() {
            return None;
        }
        let wanted = count_words(schema_text) as f64 * 0.8;
        let mut best = None;
        let mut best_size = usize::MAX;
        for el in d.descendants(BODY) {
            if !d.is_element(el) {
                continue;
            }
            let t = d.text_content(el);
            if !t.contains(&phrase) {
                continue;
            }
            let words = count_words(&t);
            if words as f64 >= wanted && words < best_size {
                best_size = words;
                best = Some(el);
            }
        }
        best
    }

    /// `findLargestHiddenContentSelector`.
    fn largest_hidden_content_selector(&self) -> Option<String> {
        let d = &self.doc;
        let mut best = None;
        let mut best_words = 0;
        for el in sel!(HIDDEN_EXACT_SKIP_SELECTOR).all(d, BODY) {
            if d.attr(el, "class").unwrap_or_default().contains("math") {
                continue;
            }
            let words = count_words(&text(d, el));
            if words > best_words {
                best = Some(el);
                best_words = words;
            }
        }
        best.filter(|_| best_words >= 30)
            .map(|b| element_selector(d, b))
    }

    /// `parseInternal` past the extractor and metadata, which `new` settled.
    pub fn parse_internal(&mut self, o: &Options) -> Result<Parsed, &'static str> {
        if self.github {
            return self.github_response();
        }
        let small = self
            .small_images
            .get_or_insert_with(|| small_images::find_small_images(&self.doc))
            .clone();
        let mut d = self.doc.clone();
        d.normalize(BODY);
        resolve_streamed_content(&mut d);
        let mut found = None;
        if let Some(s) = &o.content_selector {
            let selector = html_markdown::css::parse(s)
                .ok_or("a content selector the selector engine does not read")?;
            found = select_document(&d, &selector).first().copied();
        }
        let mut main = match found {
            Some(m) => m,
            None => find_main_content(&d).ok_or("a page with no main content")?,
        };
        if let Some(a) = sel!("[data-defuddle]").closest(&d, main) {
            main = a;
        }
        // Fallen back to the body: the element the schema.org text names, when there is one.
        if d.tag(main) == "body" {
            let schema_text =
                crate::schema::text(&serde_json::Value::Array(self.schema.clone()), 0);
            if !schema_text.is_empty()
                && let Some(found) = Self::find_element_by_schema_text(&d, &schema_text)
            {
                main = found;
            }
        }
        if !self.metadata.published.is_empty() || !self.metadata.author.is_empty() {
            metadata_block::remove_metadata_block(&mut d, main);
        }
        for w in sel!("wbr").all(&d, main) {
            d.remove(w);
        }
        if o.standardize {
            crate::standardize::footnotes_and_callouts(&mut d, main)?;
        }
        if o.remove_small_images {
            small_images::remove_small_images(&mut d, &small);
        }
        if o.remove_hidden_elements {
            hidden::remove_hidden_elements(&mut d);
        }
        if o.remove_content_patterns {
            content_patterns::remove_eyebrow_label(&mut d, main);
        }
        if o.remove_exact_selectors || o.remove_partial_selectors {
            selectors::remove_by_selector(
                &mut d,
                o.remove_exact_selectors,
                o.remove_partial_selectors,
                main,
                !o.remove_hidden_elements,
            );
        }
        if o.remove_low_scoring {
            scoring::score_and_remove(&mut d, 0, main);
        }
        if o.remove_content_patterns {
            content_patterns::remove_by_content_pattern(
                &mut d,
                main,
                &self.url,
                &self.metadata.title,
                &self.metadata.description,
            )?;
        }
        if o.standardize {
            crate::standardize::standardize_content(&mut d, main, &self.metadata.title)?;
        }
        let base_url = base_url(&self.doc, &self.url)?;
        resolve_relative_urls(&mut d, main, &base_url)?;
        images::deduplicate_images(&mut d, main);
        if let Some(best) = images::remove_cover_image(&mut d, main, &self.metadata.image)
            && !best.is_empty()
        {
            self.metadata.image = best;
        }
        let content = if strip_unsafe_elements(&mut d, main) {
            String::new()
        } else {
            html_markdown::serialize::outer_html(&d, main)
                .ok_or("svg or math in the content, which the serializer does not write")?
        };
        let word_count = count_html_words(&content);
        Ok(Parsed {
            content,
            word_count,
        })
    }
}

impl Defuddle {
    /// The site extractor's branch of parseInternal: `buildExtractorResponse` of
    /// GitHubExtractor's `extract()`, its title taking the metadata's place when it has one.
    fn github_response(&mut self) -> Result<Parsed, &'static str> {
        // The schema.org retry runs this on a sanitized copy, where Defuddle asks again.
        if !crate::github::can_extract(&self.doc, &self.url) {
            return Err("a GitHub page whose sanitized copy GitHubExtractor no longer takes");
        }
        let (html, title) = crate::github::extract(&self.doc, &self.url)?;
        let content = crate::extractor_output::sanitize(&html, &base_url(&self.doc, &self.url)?)?;
        if !title.is_empty() {
            self.metadata.title = title;
        }
        let word_count = count_html_words(&content);
        Ok(Parsed {
            content,
            word_count,
        })
    }
}

/// `resolveRelativeUrls`' base: the first `base[href]` resolved against the page URL, or the page URL.
fn base_url(doc: &Dom, url: &str) -> Result<String, &'static str> {
    let href = sel!("base[href]")
        .first(doc, 0)
        .and_then(|b| doc.attr(b, "href"))
        .filter(|h| !h.is_empty());
    match href {
        None => Ok(url.to_owned()),
        Some(h) => Base::parse(url)
            .and_then(|b| b.resolve(h))
            .ok_or("a <base> href the resolver does not vouch for"),
    }
}

/// `resolveRelativeUrls` against `base_url`.
pub(crate) fn resolve_relative_urls(d: &mut Dom, el: usize, url: &str) -> Result<(), &'static str> {
    let base = Base::parse(url).ok_or("a page URL the resolver does not read")?;
    let resolve = |u: &str| -> Result<String, &'static str> {
        let t = html_markdown::js::trim(u);
        let t = re!(r#"^\\?["']+"#).find(t).map_or(t, |m| &t[m.end()..]);
        let t = re!(r#"\\?["']+$"#).find(t).map_or(t, |m| &t[..m.start()]);
        if t.starts_with('#') {
            return Ok(t.to_owned());
        }
        base.resolve(t)
            .ok_or("a URL the resolver does not vouch for")
    };
    for name in ["href", "src"] {
        for x in select_document(
            d,
            &html_markdown::css::parse(&format!("[{name}]")).expect("selector"),
        ) {
            if x == el || !d.contains(el, x) {
                continue;
            }
            let v = d.attr(x, name).unwrap_or_default().to_owned();
            if !v.is_empty() {
                let r = resolve(&v)?;
                d.set_attr(x, name, &r);
            }
        }
    }
    for x in sel!("[srcset]").all(d, el) {
        let srcset = d.attr(x, "srcset").unwrap_or_default().to_owned();
        if srcset.is_empty() {
            continue;
        }
        let mut entries = Vec::new();
        for m in re!(r"(.+?)\s+(\d+(?:\.\d+)?[wx])").find_iter(&srcset) {
            let first = m.group(1).map(|g| &srcset[g]).unwrap_or_default();
            let mut u = html_markdown::js::trim(first);
            if !entries.is_empty() {
                u = re!(r"^,\s*").find(u).map_or(u, |c| &u[c.end()..]);
            }
            let descriptor = m.group(2).map(|g| &srcset[g]).unwrap_or_default();
            entries.push(format!("{} {}", resolve(u)?, descriptor));
        }
        let value = if entries.is_empty() {
            let mut parts = Vec::new();
            for entry in srcset.split(',') {
                let mut words: Vec<String> = split(re!(r"\s+"), html_markdown::js::trim(entry))
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
                if !words[0].is_empty() {
                    words[0] = resolve(&words[0])?;
                }
                parts.push(words.join(" "));
            }
            parts.join(", ")
        } else {
            entries.join(", ")
        };
        d.set_attr(x, "srcset", &value);
    }
    for x in sel!("[poster]").all(d, el) {
        let v = d.attr(x, "poster").unwrap_or_default().to_owned();
        if !v.is_empty() {
            let r = resolve(&v)?;
            d.set_attr(x, "poster", &r);
        }
    }
    Ok(())
}

/// `_stripUnsafeElements`: whether `el` itself was unsafe (and emptied).
pub(crate) fn strip_unsafe_elements(d: &mut Dom, el: usize) -> bool {
    let tag = d.tag(el);
    let unsafe_root = if tag == "script" {
        !d.attr(el, "type")
            .unwrap_or_default()
            .to_lowercase()
            .starts_with("math/")
    } else {
        matches!(
            tag,
            "style"
                | "noscript"
                | "template"
                | "frame"
                | "frameset"
                | "object"
                | "embed"
                | "applet"
                | "base"
                | "animate"
                | "set"
                | "animatemotion"
                | "animatetransform"
                | "animatecolor"
                | "discard"
        )
    };
    if unsafe_root {
        for (n, _) in d.attrs(el).to_vec() {
            d.remove_attr(el, &n);
        }
        for c in d.children(el) {
            d.remove(c);
        }
    }
    let dangerous = sel!(
        r#"script:not([type^="math/"]), style, noscript, template, frame, frameset, object, embed, applet, base, animate, set, animatemotion, animatetransform, animatecolor, discard"#
    );
    for x in dangerous.all(d, el) {
        d.remove(x);
    }
    let mut all = vec![el];
    all.extend(d.descendants(el));
    for x in all {
        let iframe = d.tag(x) == "iframe";
        for (n, v) in d.attrs(x).to_vec() {
            let name = n.to_lowercase();
            let drop = name.starts_with("on")
                || name == "srcdoc"
                || (["href", "src", "action", "formaction", "xlink:href"].contains(&name.as_str())
                    && dangerous_url(&v, !(name == "src" && iframe)));
            if drop {
                d.remove_attr(x, &n);
            }
        }
    }
    unsafe_root
}

/// utils/dom.ts `isDangerousUrl`.
fn dangerous_url(url: &str, allow_inline_image: bool) -> bool {
    let n: String = url
        .chars()
        .filter(|&c| !html_markdown::js::is_space(c) && c > '\u{1f}')
        .collect::<String>()
        .to_lowercase();
    if n.starts_with("javascript:") || n.starts_with("blob:") {
        return true;
    }
    if n.starts_with("data:") {
        return !(allow_inline_image && n.starts_with("data:image/"));
    }
    false
}

/// `countHtmlWords`.
pub fn count_html_words(content: &str) -> usize {
    let t = replace_all(re!(r"<[^>]*>"), content, " ");
    let t = replace_all(re!(r"&nbsp;", "i"), &t, " ");
    let t = replace_all(re!(r"&amp;", "i"), &t, "&");
    let t = replace_all(re!(r"&lt;", "i"), &t, "<");
    let t = replace_all(re!(r"&gt;", "i"), &t, ">");
    let t = replace_all(re!(r"&quot;", "i"), &t, "\"");
    let t = replace_all(re!(r"&#\d+;"), &t, " ");
    let t = replace_all(re!(r"&\w+;"), &t, " ");
    count_words(&t)
}

#[cfg(test)]
mod tests {
    use super::Defuddle;

    fn content(ld_text: &str, body: &str) -> String {
        let ld = serde_json::json!({"@type": "Article", "articleBody": ld_text}).to_string();
        let html = format!(
            "<!DOCTYPE html><html><head><title>T</title><script type=\"application/ld+json\">{ld}</script></head><body>{body}</body></html>"
        );
        let mut p = Defuddle::new(&html, "https://example.org/a").unwrap();
        p.parse(false).unwrap().content
    }

    #[test]
    fn swaps_in_longer_schema_text() {
        let long = "cedar lantern orbit maple quartz ".repeat(60);
        let long = long.trim();
        // Not in the page: the text itself.
        assert_eq!(content(long, "<article><p>tiny</p></article>"), long);
        // In the page: that element, through the pipeline again.
        let got = content(
            long,
            &format!("<article><p>tiny</p></article><div><div><p>{long}</p></div></div>"),
        );
        assert_eq!(got, format!("<div><div><p>{long}</p></div></div>"));
    }
}
