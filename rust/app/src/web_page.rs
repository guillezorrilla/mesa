//! sources/web.ts `webPage`: a public web page as an item, fetched with no sign-in, cleaned by
//! the Defuddle port (packages/core/rust/defuddle), as Markdown. A page that does not answer 2xx,
//! or answers with something other than HTML, is refused. `None` for a page the port does not
//! vouch for, which the original cleans.

use sha2::{Digest, Sha256};

use crate::item_links::{Item, ItemRef};
use crate::output::Failure;
use crate::source_fetch::Got;

/// `webPage`: page `r`, none when its HTML is unchanged since `previous` (its sha256).
pub fn page(r: &ItemRef, previous: Option<&str>) -> Got<Option<Item>> {
    let response = match crate::http::request("GET", &r.url, &[("accept", "text/html")], None)? {
        Err(message) => return Some(Err(Failure::internal(message))),
        Ok(response) => response,
    };
    if !response.ok() {
        let code = if response.status == 404 {
            "not_found"
        } else {
            "internal"
        };
        let message = format!("{} answered HTTP {}", r.url, response.status);
        return Some(Err(Failure::new(code, message)));
    }
    let kind = response
        .header("content-type")
        .unwrap_or_else(|| "text/html".to_owned());
    if !kind.contains("html") {
        let message = format!("{} is {}, not a web page", r.url, kind.split(';').next()?);
        return Some(Err(Failure::new("usage", message)));
    }
    let html = response.body;
    let revision: String = Sha256::digest(html.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if previous == Some(revision.as_str()) {
        return Some(Ok(None));
    }
    let (title, markdown) = defuddle::web::readable_page(&html, &r.url).ok()?;
    Some(Ok(Some(Item {
        title: if title.is_empty() {
            r.url.clone()
        } else {
            title
        },
        markdown,
        revision: Some(revision),
    })))
}
