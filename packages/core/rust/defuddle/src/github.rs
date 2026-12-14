//! extractors/github.ts `GitHubExtractor`: an issue's or a pull request's post and its comments,
//! built as utils/comments.ts builds them. Only what web.ts reads is made: the content and the
//! title (`document.title`); author, published, site and description go nowhere there.

use html_markdown::css::Selector;
use html_markdown::dom::Dom;

use crate::comments::{Comment, build_comment_tree, build_content_html};
use crate::constants::sel;
use crate::defuddle::select_document;
use crate::utils::re;

/// `document.querySelector(selector)`.
fn doc_first(d: &Dom, s: &Selector) -> Option<usize> {
    select_document(d, s).first().copied()
}

/// `canExtract`: a GitHub page marker, then an issue's or a pull request's.
pub fn can_extract(d: &Dom, url: &str) -> bool {
    let marked = doc_first(
        d,
        sel!(
            r#"meta[name="expected-hostname"][content="github.com"], meta[name="octolytics-url"], meta[name="github-keyboard-shortcuts"], .js-header-wrapper, #js-repo-pjax-container"#
        ),
    )
    .is_some();
    let any = |selectors: &[&Selector]| selectors.iter().any(|s| doc_first(d, s).is_some());
    if !marked {
        false
    } else if re!(r"\/issues\/\d+").find(url).is_some() {
        any(&[
            sel!(r#"[data-testid="issue-metadata-sticky"]"#),
            sel!(r#"[data-testid="issue-title"]"#),
        ])
    } else if re!(r"\/pull\/\d+").find(url).is_some() {
        any(&[
            sel!(".pull-discussion-timeline"),
            sel!(".discussion-timeline"),
            sel!(".gh-header-title"),
            sel!(".js-issue-title"),
        ])
    } else {
        false
    }
}

/// `extract()`: `(contentHtml, document.title)`.
pub fn extract(d: &Dom, url: &str) -> Result<(String, String), &'static str> {
    let (post, comments) = if re!(r"\/pull\/\d+").find(url).is_some() {
        let body = doc_first(d, sel!(r#"[id^="pullrequest-"]"#))
            .or_else(|| doc_first(d, sel!(".timeline-comment")));
        (pr_content(d, body)?, pr_comments(d, body)?)
    } else {
        (issue_content(d)?, issue_comments(d)?)
    };
    let comments = build_comment_tree(&comments);
    // linkedom's document.title: the head's first title, its text as it is.
    let title = sel!("title")
        .first(d, 1)
        .map(|t| d.text_content(t))
        .unwrap_or_default();
    Ok((build_content_html("github", &post, &comments), title))
}

/// `getIssueContent`'s content.
fn issue_content(d: &Dom) -> Result<String, &'static str> {
    let Some(container) = doc_first(d, sel!(r#"[data-testid="issue-viewer-issue-container"]"#))
    else {
        return Ok(String::new());
    };
    match sel!(r#"[data-testid="issue-body-viewer"] .markdown-body"#).first(d, container) {
        Some(body) => clean_body_content(d, body),
        None => Ok(String::new()),
    }
}

/// `extractComments`.
fn issue_comments(d: &Dom) -> Result<Vec<Comment>, &'static str> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for el in select_document(d, sel!("[data-wrapper-timeline-id]")) {
        let Some(container) = sel!(".react-issue-comment").first(d, el) else {
            continue;
        };
        let id = d.attr(el, "data-wrapper-timeline-id").unwrap_or_default();
        if id.is_empty() || !seen.insert(id.to_owned()) {
            continue;
        }
        let author = extract_author(
            d,
            container,
            &[
                sel!(".ActivityHeader-module__AuthorLink--iofTU"),
                sel!(r#"a[data-testid="avatar-link"]"#),
                sel!(r#"a[href^="/"][data-hovercard-url*="/users/"]"#),
            ],
        );
        let date = comment_date(d, container)?;
        let Some(body) = sel!(".markdown-body").first(d, container) else {
            continue;
        };
        let content = clean_body_content(d, body)?;
        if !content.is_empty() {
            out.push(Comment {
                author,
                date,
                content,
            });
        }
    }
    Ok(out)
}

/// `getPRContent`'s content.
fn pr_content(d: &Dom, pr_body: Option<usize>) -> Result<String, &'static str> {
    let body = pr_body
        .and_then(|b| sel!(".comment-body.markdown-body").first(d, b))
        .or_else(|| doc_first(d, sel!(".comment-body.markdown-body")));
    body.map_or(Ok(String::new()), |b| clean_body_content(d, b))
}

/// `extractPRComments`.
fn pr_comments(d: &Dom, pr_body: Option<usize>) -> Result<Vec<Comment>, &'static str> {
    let mut out = Vec::new();
    for comment in select_document(d, sel!(".timeline-comment, .review-comment")) {
        if pr_body.is_some_and(|b| d.contains(b, comment)) {
            continue;
        }
        let author = sel!(".author")
            .first(d, comment)
            .map(|a| html_markdown::js::trim(&d.text_content(a)).to_owned())
            .unwrap_or_default();
        let date = comment_date(d, comment)?;
        let Some(body) = sel!(".comment-body.markdown-body").first(d, comment) else {
            continue;
        };
        let content = clean_body_content(d, body)?;
        if !content.is_empty() {
            out.push(Comment {
                author,
                date,
                content,
            });
        }
    }
    Ok(out)
}

/// The first relative-time's datetime as `new Date(t).toISOString().split('T')[0]`, or "".
fn comment_date(d: &Dom, container: usize) -> Result<String, &'static str> {
    let stamp = sel!("relative-time")
        .first(d, container)
        .and_then(|t| d.attr(t, "datetime"))
        .unwrap_or_default();
    if stamp.is_empty() {
        return Ok(String::new());
    }
    utc_day(stamp).ok_or("a comment time Date parsing is not ported for")
}

/// The UTC day of an ISO time with a zone (or a bare date, read as UTC), as V8's ISO reader takes
/// it. A time with no zone is local time in JavaScript, so it is not read here.
fn utc_day(s: &str) -> Option<String> {
    let m = re!(r"^(\d{4})-(\d{2})-(\d{2})(?:T(\d{2}):(\d{2})(?::(\d{2})(?:\.\d{3})?)?(Z|[+-]\d{2}:\d{2}))?$")
        .find(s)?;
    let num = |i: usize| -> Option<i64> { m.group(i).map(|g| s[g].parse().ok())? };
    let (y, mo, day) = (num(1)?, num(2)?, num(3)?);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days_in = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1..=12).contains(&mo) || day < 1 || day > days_in[(mo - 1) as usize] {
        return None;
    }
    let mut shift = 0;
    if m.group(4).is_some() {
        let (h, mi) = (num(4)?, num(5)?);
        let sec = m.group(6).map_or(Some(0), |g| s[g].parse::<i64>().ok())?;
        if h > 23 || mi > 59 || sec > 59 {
            return None;
        }
        let zone = &s[m.group(7)?];
        let offset = if zone == "Z" {
            0
        } else {
            let (oh, om): (i64, i64) = (zone[1..3].parse().ok()?, zone[4..6].parse().ok()?);
            if oh > 23 || om > 59 {
                return None;
            }
            (oh * 60 + om) * if zone.starts_with('-') { -1 } else { 1 }
        };
        let minutes = h * 60 + mi - offset;
        shift = minutes.div_euclid(1440);
    }
    let (y, mo, day) = civil_from_days(days_from_civil(y, mo, day) + shift);
    (1..=9999)
        .contains(&y)
        .then(|| format!("{y:04}-{mo:02}-{day:02}"))
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// `extractAuthor`: the first selector's link whose href names a user, or "Unknown".
fn extract_author(d: &Dom, container: usize, selectors: &[&Selector]) -> String {
    for s in selectors {
        let Some(href) = s.first(d, container).and_then(|a| d.attr(a, "href")) else {
            continue;
        };
        if let Some(rest) = href.strip_prefix('/') {
            return rest.to_owned();
        }
        if href.contains("github.com/")
            && let Some(m) = re!(r"github\.com\/([^\/\?#]+)").find(href)
            && let Some(g) = m.group(1)
        {
            return href[g].to_owned();
        }
    }
    "Unknown".to_owned()
}

/// `cleanBodyContent`: a detached copy without buttons, menus and copy widgets, GitHub's
/// highlighted blocks as `<pre><code>`, its inner HTML trimmed.
fn clean_body_content(d: &Dom, body: usize) -> Result<String, &'static str> {
    let mut c = d.clone();
    c.remove(body);
    let root = body;
    for sel in [
        sel!(r#"button, [data-testid*="button"], [data-testid*="menu"]"#),
        sel!(".js-clipboard-copy, .zeroclipboard-container"),
    ] {
        for el in sel.all(&c, root) {
            c.remove(el);
        }
    }
    for pre in
        sel!(r#"div.highlight[class*="highlight-source-"] pre, div.highlight pre"#).all(&c, root)
    {
        let wrapper = c.parent(pre).filter(|&w| c.is_element(w));
        // A wrapper that is the copy itself, or already replaced, is left to the original.
        let Some(wrapper) = wrapper.filter(|&w| w != root && c.contains(root, w)) else {
            return Err("a GitHub code block whose wrapper is the comment body or gone");
        };
        let class = c.attr(wrapper, "class").unwrap_or_default();
        let lang = re!(r"highlight-source-(\w+)")
            .find(class)
            .and_then(|m| m.group(1).map(|g| class[g].to_owned()))
            .unwrap_or_default();
        let content = match c.attr(wrapper, "data-snippet-clipboard-copy-content") {
            Some(v) if !v.is_empty() => v.to_owned(),
            _ => c.text_content(pre),
        };
        let code = c.element("code");
        if !lang.is_empty() {
            c.set_attr(code, "class", &format!("language-{lang}"));
            c.set_attr(code, "data-lang", &lang);
        }
        c.set_text_content(code, &content);
        let new_pre = c.element("pre");
        c.append(new_pre, code);
        c.replace_with(wrapper, &[new_pre]);
    }
    let html = html_markdown::serialize::inner_html(&c, root)
        .ok_or("svg or math in a GitHub comment, which the serializer does not write")?;
    Ok(html_markdown::js::trim(&html).to_owned())
}

#[cfg(test)]
mod tests {
    use super::utc_day;

    #[test]
    fn reads_the_utc_day_as_v8_does() {
        assert_eq!(
            utc_day("2024-03-15T10:00:00Z").as_deref(),
            Some("2024-03-15")
        );
        assert_eq!(utc_day("2024-03-15").as_deref(), Some("2024-03-15"));
        assert_eq!(
            utc_day("2024-03-15T23:30:00-02:00").as_deref(),
            Some("2024-03-16")
        );
        assert_eq!(
            utc_day("2024-03-01T00:30:00+01:00").as_deref(),
            Some("2024-02-29")
        );
        assert_eq!(utc_day("2024-02-30"), None);
        assert_eq!(utc_day("2024-03-15T10:00:00"), None);
    }
}
