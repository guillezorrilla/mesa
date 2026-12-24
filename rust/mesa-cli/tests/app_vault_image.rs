//! An image of the vault as `mesa vault read` gives it, for the app to show.
#![cfg(debug_assertions)]

// Only common::Live: the recorded cases' half of the harness goes unused here.
#[allow(dead_code)]
mod common;

use common::Live;

#[test]
fn an_image_is_read_with_its_bytes_and_another_attachment_is_not() {
    let live = Live::new();
    let raw = live.home.join("vault/raw");
    std::fs::create_dir_all(&raw).unwrap();
    std::fs::write(raw.join("tide.png"), b"body").unwrap();
    std::fs::write(raw.join("tide.pdf"), b"body").unwrap();
    let read = |path| live.json(&["vault", "read", path, "--json"], &[])["data"].clone();
    let image = read("raw/tide.png");
    assert_eq!(image["preview"], "image");
    assert_eq!(image["type"], "image/png");
    assert_eq!(image["bytes"], "Ym9keQ==");
    let other = read("raw/tide.pdf");
    assert_eq!(other["preview"], "unsupported");
    assert!(other.get("bytes").is_none());
}
