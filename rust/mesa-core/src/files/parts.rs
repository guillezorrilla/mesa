//! The files beside an HTML page that its text names, so a preview follows them too.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use crate::projects::files::Want;
use crate::shared::text::js_regex::JsRegex;

/// The value of a `src` or `href`, quoted or bare, or the address in a `url()`.
static NAMED: LazyLock<JsRegex> = LazyLock::new(|| {
    JsRegex::new(
        r#"\b(?:src|href)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))|\burl\(\s*["']?([^"')]+)"#,
        "i",
    )
});
/// The most a page is followed by, as each is looked at every few seconds.
const MOST: usize = 200;

/// A line for each file of the page at `path`, in its own folder `own` or below, with its stamp.
// shortcut: what only a stylesheet, a script or a `srcset` names is not followed; read those too when
// someone misses it.
pub(super) fn stamps(root: &str, path: &str, own: &str, html: &str) -> String {
    let units: Vec<u16> = html.encode_utf16().collect();
    let found = NAMED.find_all(&units);
    let named = found
        .iter()
        .filter_map(|at| (1..=4).find_map(|i| at.text(i)));
    let files: BTreeSet<String> = named.filter_map(|name| beside(path, own, &name)).collect();
    let stamp = |file: &String| {
        let target = super::target(root, file, Want::File).ok()?;
        let there = std::fs::metadata(target).ok()?;
        Some(format!("{file} {}\n", super::stamp::stamp(&there)))
    };
    files.iter().take(MOST).filter_map(stamp).collect()
}

/// The path in the checkout of what the page names, when the page may load it unasked and it is no
/// page itself.
fn beside(path: &str, own: &str, name: &str) -> Option<String> {
    let page = url::Url::from_file_path(Path::new("/").join(path)).ok()?;
    let there = page.join(name).ok().filter(|url| url.scheme() == "file")?;
    let there = there.to_file_path().ok()?;
    let file = there.strip_prefix("/").ok()?.to_str()?;
    let hidden = super::preview::is_hidden(super::preview::below(own, file)?);
    let is_page = super::preview::page_path(file).is_ok();
    (!hidden && !is_page).then(|| file.to_owned())
}
