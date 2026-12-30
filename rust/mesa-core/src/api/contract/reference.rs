//! Offline documentation uses only the public label and the same examples as Markdown.
use std::fmt::Write;

use crate::decisions::guardrail::patterns::secret_in;

pub(super) const INTRO: &str =
    "Generated locally by Mesa API Studio. Replace the example host and placeholders before use.";

// Ordinary OpenAPI titles and descriptions can contain private project names.
pub(super) fn title(spec: &serde_json::Value) -> String {
    let label = spec["info"]["x-mesa-brand"]
        .as_str()
        .map(str::trim)
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 48
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b" -".contains(&b))
                && secret_in(s.as_bytes()).is_none()
        });
    match label {
        Some(brand) => format!("{brand} API reference"),
        None => "API reference".into(),
    }
}

pub(super) fn start(title: &str) -> String {
    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<style>
:root {{ color-scheme: light dark; --ink: CanvasText; --rule: color-mix(in srgb, CanvasText 20%, Canvas); --code: color-mix(in srgb, CanvasText 6%, Canvas); --sans: system-ui,sans-serif; --mono: ui-monospace,monospace }}
html,body {{ overflow-x: clip }}
body {{ margin: 0; color: var(--ink); font: 1rem/1.6 var(--sans) }}
main {{ max-width: 54rem; margin: auto; padding: 2rem 5% 4rem; overflow-wrap: anywhere }}
section {{ margin-top: 2rem; border-top: 1px solid var(--rule) }}
h2 {{ font: 600 1.15rem var(--mono) }}
pre {{ background: var(--code); padding: 1rem; border-radius: .5rem; white-space: pre-wrap; font: .9rem/1.6 var(--mono) }}
</style></head><body><main><h1>{title}</h1><p>{INTRO}</p>
"#
    )
}

pub(super) fn operation(html: &mut String, label: &str, codes: &str, example: &str) {
    writeln!(html, "<section><h2>{label}</h2>").unwrap();
    if !codes.is_empty() {
        writeln!(html, "<p>Responses: {codes}</p>").unwrap();
    }
    let text = example
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    writeln!(html, "<pre><code>{text}</code></pre></section>").unwrap();
}
