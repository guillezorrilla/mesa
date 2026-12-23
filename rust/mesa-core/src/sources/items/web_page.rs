//! sources/web.ts `webPage`: a public web page as an item, fetched with no sign-in, cleaned by
//! the Defuddle port (rust/crates/defuddle), as Markdown. A page that does not answer 2xx,
//! or answers with something other than HTML, is refused.

use sha2::{Digest, Sha256};

use crate::cli::output::Failure;
use crate::sources::fetch::Got;
use crate::sources::items::links::{Item, ItemRef};

/// `webPage`: page `r`, none when its HTML is unchanged since `previous` (its sha256).
pub fn page(r: &ItemRef, previous: Option<&str>) -> Got<Option<Item>> {
    if let Err(refused) = crate::profile::managed::rules::source(crate::profile::managed::WEB) {
        return Some(Err(refused));
    }
    let response =
        match crate::shared::net::http::request("GET", &r.url, &[("accept", "text/html")], None)? {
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
    let (title, markdown) = defuddle::web::readable_page(&html, &r.url);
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
