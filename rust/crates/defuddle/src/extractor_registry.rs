//! extractor-registry.ts `findExtractor`, for the one site extractor this port has: GitHubExtractor
//! (github.rs). shortcut: pages the other extractors claim (X, Reddit, YouTube, Hacker News, chat
//! transcripts, Medium, Substack, Wikipedia, Steam events and the rest) go through Defuddle's
//! generic extraction; port an extractor when its pages need their own reading.

use html_markdown::dom::Dom;

use crate::utils::re;

/// Whether GitHubExtractor takes the page.
pub fn github(d: &Dom, url: &str, domain: &str) -> bool {
    let github =
        domain.contains("github.com") || re!(r"^https?:\/\/github\.com\/.*").find(url).is_some();
    github && crate::github::can_extract(d, url)
}

#[cfg(test)]
mod tests {
    use super::github;

    fn page(head: &str) -> html_markdown::dom::Dom {
        let html = format!("<!DOCTYPE html><html><head>{head}</head><body><p>x</p></body></html>");
        html_markdown::parse::parse_document(&html)
    }

    #[test]
    fn github_claims_only_its_marked_issue_pages() {
        let url = "https://github.com/a/b/issues/3";
        assert!(!github(&page(""), url, "github.com"));
        let marked = page(r#"<meta name="octolytics-url" content="x">"#);
        assert!(!github(&marked, url, "github.com"));
        let issue =
            page(r#"<meta name="octolytics-url" content="x"><meta data-testid="issue-title">"#);
        assert!(github(&issue, url, "github.com"));
        assert!(!github(&marked, "https://github.com/a/b", "github.com"));
    }
}
