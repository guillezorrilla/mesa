//! The twin's Rust side: JSON lines in, JSON lines out.
//! `twin parse`: each page's body as linkedom writes it. `twin hm`: html-markdown's recorded cases.
//! `twin page`: each page through `readable_page`.

use std::io::BufRead;

use serde_json::{Value, json};

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(&line).unwrap();
        let out = match mode.as_str() {
            "parse" => {
                let html = v["html"].as_str().unwrap();
                match html_markdown::parse::parse_document(html) {
                    Some(d) => {
                        json!({"name": v["name"], "body": html_markdown::serialize::outer_html(&d, html_markdown::dom::BODY)})
                    }
                    None => json!({"name": v["name"], "body": null}),
                }
            }
            "hm" => {
                let a = &v["args"];
                let got = html_markdown::convert::html_to_markdown(
                    a[0].as_str().unwrap(),
                    a[1].as_str().unwrap(),
                );
                match got {
                    Ok(md) => {
                        json!({"same": v.get("ok").and_then(Value::as_str) == Some(md.as_str())})
                    }
                    Err(_) => json!({"same": null}),
                }
            }
            "select" => {
                let (html, url) = (v["html"].as_str().unwrap(), v["url"].as_str().unwrap());
                match defuddle::defuddle::Defuddle::new(html, url) {
                    Ok(p) => {
                        let mut clone = p.doc.clone();
                        clone.normalize(html_markdown::dom::BODY);
                        let main = defuddle::defuddle::find_main_content(&clone);
                        json!({"name": v["name"], "title": p.metadata.title, "selector": main.map(|m| format!("html > {}", defuddle::defuddle::element_selector(&clone, m)))})
                    }
                    Err(e) => json!({"name": v["name"], "fallback": e}),
                }
            }
            "steps" => steps(&v),
            "content" | "content-std" => {
                let (html, url) = (v["html"].as_str().unwrap(), v["url"].as_str().unwrap());
                let got = defuddle::defuddle::Defuddle::new(html, url).and_then(|mut p| {
                    p.parse(mode == "content-std")
                        .map(|r| (p.metadata.title.clone(), r))
                });
                match got {
                    Ok((title, r)) => {
                        json!({"name": v["name"], "title": title, "content": r.content, "words": r.word_count})
                    }
                    Err(e) => json!({"name": v["name"], "fallback": e}),
                }
            }
            _ => {
                let (html, url) = (v["html"].as_str().unwrap(), v["url"].as_str().unwrap());
                match defuddle::web::readable_page(html, url) {
                    Ok((title, markdown)) => {
                        json!({"name": v["name"], "title": title, "markdown": markdown})
                    }
                    Err(e) => json!({"name": v["name"], "fallback": e}),
                }
            }
        };
        println!("{out}");
    }
}

/// Defuddle's parseInternal steps on the clone up to removeByContentPattern; the body after them.
fn steps(v: &Value) -> Value {
    let (html, url) = (v["html"].as_str().unwrap(), v["url"].as_str().unwrap());
    let p = match defuddle::defuddle::Defuddle::new(html, url) {
        Ok(p) => p,
        Err(e) => return json!({"name": v["name"], "fallback": e}),
    };
    let mut d = p.doc.clone();
    d.normalize(html_markdown::dom::BODY);
    let small = defuddle::removals::small_images::find_small_images(&p.doc);
    let main = defuddle::defuddle::find_main_content(&d).unwrap();
    if !p.metadata.published.is_empty() || !p.metadata.author.is_empty() {
        defuddle::removals::metadata_block::remove_metadata_block(&mut d, main);
    }
    for w in html_markdown::css::parse("wbr").unwrap().all(&d, main) {
        d.remove(w);
    }
    defuddle::removals::small_images::remove_small_images(&mut d, &small);
    defuddle::removals::hidden::remove_hidden_elements(&mut d);
    defuddle::removals::content_patterns::remove_eyebrow_label(&mut d, main);
    defuddle::removals::selectors::remove_by_selector(&mut d, true, true, main, false);
    defuddle::removals::scoring::score_and_remove(&mut d, 0, main);
    if let Err(e) = defuddle::removals::content_patterns::remove_by_content_pattern(
        &mut d,
        main,
        url,
        &p.metadata.title,
        &p.metadata.description,
    ) {
        return json!({"name": v["name"], "fallback": e});
    }
    json!({"name": v["name"], "body": html_markdown::serialize::outer_html(&d, html_markdown::dom::BODY)})
}
