//! extractor-registry.ts `findExtractor`: a site extractor claims the page by its URL and its
//! `canExtract`. GitHubExtractor's and the catch-all BbcodeDataExtractor's checks are ported (each
//! claims nothing without its markers); a URL another extractor's pattern matches is not vouched
//! for.

use html_markdown::dom::Dom;

use crate::constants::sel;
use crate::utils::re;

/// `Ok` when no extractor takes the page.
pub fn unclaimed(d: &Dom, url: &str, domain: &str) -> Result<(), &'static str> {
    const DOMAINS: &[&str] = &[
        "x.com",
        "twitter.com",
        "mail.google.com",
        "reddit.com",
        "youtube.com",
        "youtu.be",
        "bilibili.com",
        "news.ycombinator.com",
        "claude.ai",
        "linkedin.com",
        "threads.net",
        "threads.com",
        "bsky.app",
        "medium.com",
        "wiki.c2.com",
        "substack.com",
        "nytimes.com",
        "wikipedia.org",
        "leetcode.com",
        "lwn.net",
    ];
    let patterns = [
        re!(r"\/x\.com\/.*"),
        re!(r"^https:\/\/[^\/]+\.reddit\.com"),
        re!(r"youtube\.com\/watch\?v=.*"),
        re!(r"youtu\.be\/.*"),
        re!(r"www\.bilibili\.com\/video\/BV[0-9A-Za-z]+"),
        re!(r"^https?:\/\/chatgpt\.com\/(c|share)\/.*"),
        re!(r"^https?:\/\/claude\.ai\/(chat|share)\/.*"),
        re!(r"^https?:\/\/grok\.com\/(chat|share)(\/.*)?$"),
        re!(r"^https?:\/\/gemini\.google\.com\/app\/.*"),
        re!(r"\.medium\.com"),
        re!(r"^https?:\/\/substack\.com\/@[^/]+\/note\/.+"),
        re!(r"^https?:\/\/substack\.com\/home\/post\/p-\d+"),
        re!(r"\/@[^/]+\/\d+"),
        re!(r"\/t\/[^/]+\/\d+"),
    ];
    if DOMAINS.iter().any(|p| domain.contains(p)) || patterns.iter().any(|r| r.find(url).is_some())
    {
        return Err("a page URL a site extractor claims");
    }
    let github =
        domain.contains("github.com") || re!(r"^https?:\/\/github\.com\/.*").find(url).is_some();
    if github && github_can_extract(d, url) {
        return Err("a GitHub issue or pull request page GitHubExtractor may take");
    }
    // BbcodeDataExtractor.canExtract reads #application_config's data-partnereventstore.
    if sel!("#application_config")
        .first(d, 0)
        .is_some_and(|c| d.attr(c, "data-partnereventstore").is_some())
    {
        return Err("a Steam-style event page BbcodeDataExtractor may take");
    }
    Ok(())
}

/// GitHubExtractor.canExtract: a GitHub page marker, then an issue's or a pull request's.
fn github_can_extract(d: &Dom, url: &str) -> bool {
    let marked = sel!(
        r#"meta[name="expected-hostname"][content="github.com"], meta[name="octolytics-url"], meta[name="github-keyboard-shortcuts"], .js-header-wrapper, #js-repo-pjax-container"#
    )
    .first(d, 0)
    .is_some();
    let any = |selectors: &[&html_markdown::css::Selector]| {
        selectors.iter().any(|s| s.first(d, 0).is_some())
    };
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

#[cfg(test)]
mod tests {
    use super::unclaimed;

    fn page(head: &str) -> html_markdown::dom::Dom {
        let html = format!("<!DOCTYPE html><html><head>{head}</head><body><p>x</p></body></html>");
        html_markdown::parse::parse_document(&html).unwrap()
    }

    #[test]
    fn github_claims_only_its_marked_issue_pages() {
        let url = "https://github.com/a/b/issues/3";
        assert!(unclaimed(&page(""), url, "github.com").is_ok());
        assert!(unclaimed(&page(""), "https://github.com/a/b", "github.com").is_ok());
        let marked = page(r#"<meta name="octolytics-url" content="x">"#);
        assert!(unclaimed(&marked, url, "github.com").is_ok());
        let issue =
            page(r#"<meta name="octolytics-url" content="x"><meta data-testid="issue-title">"#);
        assert!(unclaimed(&issue, url, "github.com").is_err());
        assert!(unclaimed(&marked, "https://github.com/a/b", "github.com").is_ok());
        assert!(unclaimed(&page(""), "https://github.com/@a/12", "github.com").is_err());
    }
}
