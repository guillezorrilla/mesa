//! Reads cases, one JSON object per line, and prints what core's writers make of each with this
//! port: `{"src", "ops"}` parses src, applies setPath's edits (`["set", keys, value]`,
//! `["del", keys]`) and prints `toString()`; `{"data", "header"}` is writeYaml's
//! `parseDocument(stringify(data))` under the header. The output twin compares it with yaml's.

use std::io::{BufRead, Write};
use yaml::{Js, Kind};

fn text(v: &Js) -> String {
    match v {
        Js::Str(s) => String::from_utf16(s).unwrap(),
        _ => panic!("not a string"),
    }
}

fn keys(v: &Js) -> Vec<String> {
    match v {
        Js::Arr(items) => items.iter().map(text).collect(),
        _ => panic!("not a path"),
    }
}

fn run(case: &Js) -> Result<String, String> {
    if let Some(data) = case.get("data") {
        let mut doc = yaml::parse_document(&yaml::stringify(data)?);
        if let Some(h) = case.get("header") {
            doc.comment_before = Some(format!(" {}", text(h)));
        }
        return doc.to_string();
    }
    let mut doc = yaml::parse_document(&text(case.get("src").unwrap()));
    if let Some(u) = &doc.unsupported {
        return Err(format!("unsupported: {u}"));
    }
    if !doc.errors.is_empty() {
        return Err("Document with errors cannot be stringified".into());
    }
    let ops = match case.get("ops") {
        Some(Js::Arr(ops)) => ops.clone(),
        _ => Vec::new(),
    };
    for op in &ops {
        let Js::Arr(parts) = op else { panic!() };
        let ks = keys(&parts[1]);
        let k: Vec<&str> = ks.iter().map(String::as_str).collect();
        if text(&parts[0]) == "set" {
            doc.set_in(&k, &parts[2])?;
            if let Some(parent) = doc.get_in_mut(&k[..k.len() - 1])
                && matches!(parent.kind, Kind::Map(_))
                && !parent.raw
            {
                parent.flow = Some(false);
            }
        } else {
            if doc.has_in(&k) {
                doc.delete_in(&k)?;
            }
            for depth in (1..k.len()).rev() {
                let empty = matches!(doc.get_in(&k[..depth]), Some(n) if !n.raw && matches!(&n.kind, Kind::Map(m) if m.is_empty()));
                if !empty {
                    break;
                }
                doc.delete_in(&k[..depth])?;
            }
        }
    }
    doc.to_string()
}

fn main() {
    let stdin = std::io::stdin();
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for line in stdin.lock().lines() {
        let case = js_json::parse(&line.unwrap()).expect("a JSON case");
        let row = match run(&case) {
            Ok(s) => serde_json::json!({ "out": s }),
            Err(m) if m.starts_with("unsupported") => serde_json::json!({ "unsupported": m }),
            Err(m) => serde_json::json!({ "throws": m }),
        };
        writeln!(out, "{row}").unwrap();
    }
}
