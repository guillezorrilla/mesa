//! extractor-registry.ts `findExtractor`: a site extractor claims the page by its URL. Only the
//! catch-all BbcodeDataExtractor is ported (it claims nothing without its config element); a URL
//! another extractor's pattern matches is not vouched for.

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
        "github.com",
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
        re!(r"^https?:\/\/github\.com\/.*"),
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
    // BbcodeDataExtractor.canExtract reads #application_config's data-partnereventstore.
    if sel!("#application_config")
        .first(d, 0)
        .is_some_and(|c| d.attr(c, "data-partnereventstore").is_some())
    {
        return Err("a Steam-style event page BbcodeDataExtractor may take");
    }
    Ok(())
}
