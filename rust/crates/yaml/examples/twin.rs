//! Reads JSON strings, one per line, and prints what `parseDocument` gives for each: the
//! error codes with the first one's line and column, the warnings, and `toJS()`; the fuzz
//! twin compares it with the package's.

use std::io::{BufRead, Write};

fn main() {
    let stdin = std::io::stdin();
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for line in stdin.lock().lines() {
        let text: String = serde_json::from_str(&line.unwrap()).unwrap();
        let doc = yaml::parse_document(&text);
        let first = doc.errors.first().map(|e| {
            let at = e.at().unwrap();
            serde_json::json!([e.code, at.line, at.col])
        });
        let codes: Vec<&str> = doc.errors.iter().map(|e| e.code).collect();
        let warnings: Vec<&str> = doc.warnings.iter().map(|e| e.code).collect();
        let value = match doc.to_js() {
            Ok(v) => v.to_value(),
            Err(yaml::ToJsError::Reference(m)) => serde_json::json!({ "$throws": m }),
            Err(yaml::ToJsError::Unsupported(m)) => serde_json::json!({ "$unsupported": m }),
            Err(yaml::ToJsError::Error(m)) => serde_json::json!({ "$throws": m }),
        };
        let row = serde_json::json!({ "first": first, "errors": codes, "warnings": warnings, "value": value });
        writeln!(out, "{row}").unwrap();
    }
}
