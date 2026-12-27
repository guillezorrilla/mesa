//! `mesa vault read`: vault/reader.ts `readVaultItem` (one item as the reader shows it: the
//! inventory's item, its Obsidian URI, its backlinks, its preview), service.ts `readAsCaller` (from a
//! session's window its agent opened it: decisions/opened-note.ts `noteOpened`), and the CLI's
//! vault/text.ts `readText`. A note whose frontmatter shared/formats/yaml.rs leaves to the original goes there.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::notes::content::PREFIX;
use crate::library::notes::shelf::Shelf;
use crate::shared::formats::schema::{self, is_js_space, js_trim};
use crate::vault::reading::links::{Resolution, index, resolve_links};

pub fn answer(call: &Call) -> Option<ExitCode> {
    if call.values.given("source") {
        let config = match crate::profile::config::loaded(call) {
            Ok(config) => config,
            Err(code) => return Some(code),
        };
        return Some(
            match crate::vault::capture::source::open(call, &config, call.arg("path")) {
                Some(data) => {
                    crate::cli::output::say_data(call.json, &data, data["excerpt"].as_str()?)
                }
                None => Failure::new(
                    "not_found",
                    "No verified conversation excerpt is available for this note",
                )
                .answer(call.json),
            },
        );
    }
    if let Some(path) = call.arg("path").strip_prefix(PREFIX) {
        return Some(company_note(call, path));
    }
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    // ConfigSchema requires the vault.
    let vault = config["vault"].as_str().unwrap_or_default();
    let mut read = match read_item(
        vault,
        call.arg("path"),
        crate::profile::context::agent().is_some(),
    )? {
        Ok(read) => read,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let own = match crate::receipts::record_scope::caller_found(call) {
        Ok(own) => own,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    if let Some(own) = own {
        note_opened(call, &own, read["path"].as_str().unwrap_or_default())?;
    }
    if let Some(version) = crate::vault::capture::source::version(call, vault, &read) {
        read.insert("captureVersion".into(), version);
    }
    let text = read_text(&read);
    Some(crate::cli::output::say_data(
        call.json,
        &Value::Object(read),
        &text,
    ))
}

/// The company's note at `path`, which has no address in Obsidian and is no note of a session's own.
pub fn company_note(call: &Call, path: &str) -> ExitCode {
    let shelf = Shelf::here(call);
    match crate::library::notes::read::read(shelf.as_ref(), path) {
        Err(failure) => failure.answer(call.json),
        Ok(read) => {
            let text = shelf.map_or(String::new(), |s| {
                crate::library::notes::read::text(&s, &read)
            });
            crate::cli::output::say_data(call.json, &Value::Object(read), &text)
        }
    }
}

/// `readVaultItem`: a path out of scope, or an unavailable item, is usage; one not listed not_found.
pub fn read_item(
    vault: &str,
    path: &str,
    agent: bool,
) -> Option<Result<Map<String, Value>, Failure>> {
    let (refused, at) = crate::vault::scope::out_of_scope(vault, path)?;
    if let Some(why) = refused {
        return Some(Err(Failure::new(
            "usage",
            format!("vault path {path} is {why}"),
        )));
    }
    match std::fs::metadata(vault) {
        Err(_) => {
            let message = format!("vault {vault} does not exist; run mesa vault init");
            return Some(Err(Failure::new("not_found", message)));
        }
        Ok(meta) if !meta.is_dir() => {
            let message = format!("vault {vault} is not a folder");
            return Some(Err(Failure::new("invalid_config", message)));
        }
        Ok(_) => {}
    }
    let items = crate::vault::reading::list::inventory_all(vault)?;
    let Some(item) = items.iter().find(|i| i["path"] == at.as_str()) else {
        let message = format!("no item at {path} in {vault}");
        return Some(Err(Failure::new("not_found", message)));
    };
    let file = Path::new(vault).join(&at);
    let kind = item["kind"].as_str()?;
    let unavailable = item.get("unavailable").and_then(Value::as_str);
    // An unreadable note keeps its preview; an unreadable folder still refuses.
    let unreadable_note = kind == "markdown"
        && unavailable == Some("unreadable")
        && std::fs::metadata(&file).is_ok_and(|m| m.is_file());
    if let Some(why) = unavailable.filter(|_| !unreadable_note) {
        return Some(Err(Failure::new(
            "usage",
            format!("vault path {at} is {why}"),
        )));
    }
    let paths: Vec<&str> = items.iter().filter_map(|i| i["path"].as_str()).collect();
    let links = index(&paths);
    let mut read = item.clone();
    read.insert("uri".into(), json!(uri(vault, &at)));
    read.insert(
        "backlinks".into(),
        json!(backlinks(vault, &items, &links, &at)?),
    );
    read.extend(preview(kind, &file, &links, &at)?);
    if agent
        && (read.contains_key("impactLesson")
            || read
                .get("frontmatter")
                .and_then(|f| f.get(super::decision::LESSON_SOURCE))
                .is_some())
    {
        return Some(Err(Failure::usage(
            "Impact lessons are private to matching prompts",
        )));
    }
    crate::vault::tidy::citation::enrich(vault, &at, &mut read);
    Some(Ok(read))
}

/// `obsidianUri(vault, note)`.
fn uri(vault: &str, note: &str) -> String {
    let name = Path::new(vault)
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let encode = crate::shared::net::http::encode_uri_component;
    format!(
        "obsidian://open?vault={}&file={}",
        encode(&name),
        encode(note)
    )
}

/// A file read as `readFileSync(file, 'utf8')` reads it; none when it does not open.
fn text_of(file: &Path) -> Option<String> {
    let bytes = std::fs::read(file).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// `backlinksOf`: every other readable note with a link that resolves to `path`.
fn backlinks(
    vault: &str,
    items: &[Map<String, Value>],
    links: &crate::vault::reading::links::Index,
    path: &str,
) -> Option<Vec<String>> {
    let mut found = Vec::new();
    for note in items {
        let at = note["path"].as_str()?;
        if note["kind"] != "markdown" || note.contains_key("unavailable") || at == path {
            continue;
        }
        let Some(text) = text_of(&Path::new(vault).join(at)) else {
            continue;
        };
        let body = crate::vault::reading::note::parse_note(&text)?.1;
        let here = resolve_links(links, at, body)?
            .iter()
            .any(|l| matches!(&l.resolution, Resolution::Resolved(p) if p == path));
        if here {
            found.push(at.to_owned());
        }
    }
    Some(found)
}

fn unsupported(reason: &str) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("preview".into(), json!("unsupported"));
    m.insert("reason".into(), json!(reason));
    m
}

/// `previewOf`.
fn preview(
    kind: &str,
    file: &Path,
    links: &crate::vault::reading::links::Index,
    path: &str,
) -> Option<Map<String, Value>> {
    match kind {
        "attachment" => {
            let Some((mime, bytes)) = crate::files::show::image(file) else {
                return Some(unsupported(
                    "Mesa previews only images of up to 50 MB here, not audio, video, or PDFs",
                ));
            };
            let mut m = Map::new();
            m.insert("preview".into(), json!("image"));
            m.insert("type".into(), json!(mime));
            m.insert(
                "bytes".into(),
                json!(crate::shared::formats::base64url::standard(&bytes)),
            );
            return Some(m);
        }
        "other" => {
            return Some(unsupported(
                "Mesa previews only Markdown, canvases, and bases",
            ));
        }
        _ => {}
    }
    let Some(text) = text_of(file) else {
        return Some(unsupported("the system does not let Mesa read it"));
    };
    let mut m = Map::new();
    match kind {
        "base" => {
            m.insert("preview".into(), json!("base"));
            m.insert("yaml".into(), json!(text));
            if let Some(views) = base_views(&text)? {
                m.insert("views".into(), json!(views));
            }
        }
        "canvas" => return canvas_of(&text),
        _ => {
            return markdown(&text, links, path);
        }
    }
    Some(m)
}

/// A note's preview: its properties, its body and where the links in it lead.
pub fn markdown(
    text: &str,
    links: &crate::vault::reading::links::Index,
    path: &str,
) -> Option<Map<String, Value>> {
    let (frontmatter, body) = crate::vault::reading::note::parse_note(text)?;
    let found: Vec<Value> = resolve_links(links, path, body)?
        .iter()
        .map(|l| l.json(body))
        .collect();
    let mut m = Map::new();
    m.insert("preview".into(), json!("markdown"));
    m.insert("frontmatter".into(), frontmatter);
    m.insert("body".into(), json!(body));
    m.insert("links".into(), Value::Array(found));
    Some(m)
}

/// bases.ts `baseViews`: every view's name, when each has one; `Some(None)` when not. `None` for
/// YAML shared/formats/yaml.rs leaves to the original.
fn base_views(text: &str) -> Option<Option<Vec<String>>> {
    if text.chars().all(|c| matches!(c, ' ' | '\n' | '\r')) {
        return Some(None);
    }
    let base = crate::shared::formats::yaml::parse(text)?;
    let Some(views) = base.get("views").and_then(Value::as_array) else {
        return Some(None);
    };
    let names: Vec<String> = views
        .iter()
        .filter_map(|v| v.get("name")?.as_str().filter(|n| !js_trim(n).is_empty()))
        .map(String::from)
        .collect();
    Some((names.len() == views.len()).then_some(names))
}

/// `canvasOf`: a JSON Canvas file's node and edge counts, its text nodes' text, and its geometry
/// as canvas.ts `parseCanvas` reads it (null when malformed).
pub fn canvas_of(text: &str) -> Option<Map<String, Value>> {
    let canvas = if js_trim(text).is_empty() {
        json!({})
    } else {
        match crate::shared::formats::js_json::parse(text)? {
            Some(Value::Null) | None => return Some(unsupported("it is not a JSON Canvas file")),
            Some(v) => v,
        }
    };
    let nodes = canvas.get("nodes").and_then(Value::as_array);
    let texts: Vec<&Value> = nodes
        .into_iter()
        .flatten()
        .filter(|n| {
            n.get("type") == Some(&json!("text")) && n.get("text").is_some_and(Value::is_string)
        })
        .map(|n| &n["text"])
        .collect();
    let edges = canvas
        .get("edges")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let mut m = Map::new();
    m.insert("preview".into(), json!("canvas"));
    m.insert("nodes".into(), json!(nodes.map_or(0, Vec::len)));
    m.insert("edges".into(), json!(edges));
    m.insert("texts".into(), json!(texts));
    m.insert(
        "canvas".into(),
        parse_canvas(&canvas).unwrap_or(Value::Null),
    );
    Some(m)
}

/// canvas.ts `parseCanvas`: JSON Canvas 1.0's geometry as its zod schema parses it, with unique
/// node and edge ids and every edge between nodes there.
fn parse_canvas(input: &Value) -> Option<Value> {
    use schema::{Only, Strip, Union, def, list, opt, text};
    // z.number().int(): a safe integer.
    let int = || schema::int(-9_007_199_254_740_991.0, 9_007_199_254_740_991.0);
    let node = |kind: &'static str, more: Vec<(&'static str, schema::S)>| {
        let mut fields = vec![
            ("id", text()),
            ("x", int()),
            ("y", int()),
            ("width", int()),
            ("height", int()),
            ("type", Only(json!(kind))),
        ];
        fields.extend(more);
        Strip(fields)
    };
    let shape = Strip(vec![
        (
            "nodes",
            def(
                list(Union(vec![
                    node("text", vec![("text", text())]),
                    node("file", vec![("file", text()), ("subpath", opt(text()))]),
                    node("link", vec![("url", text())]),
                    node("group", vec![("label", opt(text()))]),
                ])),
                json!([]),
            ),
        ),
        (
            "edges",
            def(
                list(Strip(vec![
                    ("id", text()),
                    ("fromNode", text()),
                    ("toNode", text()),
                    ("label", opt(text())),
                ])),
                json!([]),
            ),
        ),
    ]);
    let parsed = schema::parse(&shape, Some(input))??;
    let ids = |items: &Value| -> Vec<String> {
        items
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|i| i["id"].as_str().map(String::from))
            .collect()
    };
    let unique =
        |ids: &[String]| ids.iter().collect::<std::collections::HashSet<_>>().len() == ids.len();
    let nodes = ids(&parsed["nodes"]);
    if !unique(&nodes) || !unique(&ids(&parsed["edges"])) {
        return None;
    }
    let joined = parsed["edges"].as_array()?.iter().all(|e| {
        ["fromNode", "toNode"].iter().all(|k| {
            e[*k]
                .as_str()
                .is_some_and(|id| nodes.iter().any(|n| n == id))
        })
    });
    joined.then_some(crate::shared::formats::js_json::normalize(&parsed))
}

/// `noteOpened`: logs that the agent of `session` opened `note`, when advice in the last 30 days
/// named that note to this very session; once per advice.
pub fn note_opened(call: &Call, session: &Map<String, Value>, note: &str) -> Option<()> {
    const ADVICE_MS: i64 = 30 * 86_400_000;
    let dir = crate::profile::context::path_of(call, "decisionLog");
    let id = session
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let since = crate::shared::state::iso(crate::shared::state::now_ms() - ADVICE_MS);
    let filter = crate::decisions::log::Filter {
        since: Some(&since),
        session: Some(id),
        project: None,
    };
    let lines = crate::decisions::log::read(Path::new(&dir), &filter)?;
    let Some(advised) = lines.iter().find(|e| {
        e.is_decision()
            && e.text("site") == Some("relevance")
            && e.fields.get("changed") == Some(&json!(true))
            && e.text("note") == Some(note)
    }) else {
        return Some(());
    };
    // openedAfter.
    let opened = lines.iter().any(|e| {
        e.status() == "opened"
            && e.text("session") == advised.text("session")
            && e.text("note") == advised.text("note")
            && e.at() >= advised.at()
    });
    if !opened {
        let mut line = Map::new();
        line.insert("session".into(), json!(id));
        line.insert(
            "project".into(),
            session.get("project").cloned().unwrap_or_default(),
        );
        line.insert("status".into(), json!("opened"));
        line.insert("note".into(), json!(note));
        crate::decisions::log::append(Path::new(&dir), line);
    }
    Some(())
}

/// `trimEnd`.
fn trim_end(s: &str) -> &str {
    s.trim_end_matches(is_js_space)
}

/// `Object.entries(value)`: an object's, an array's or a string's (each character), none of
/// anything else.
fn entries(value: &Value) -> Vec<(String, Value)> {
    match value {
        Value::Object(m) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v.clone()))
            .collect(),
        Value::String(s) => s
            .chars()
            .enumerate()
            .map(|(i, c)| (i.to_string(), json!(c.to_string())))
            .collect(),
        _ => Vec::new(),
    }
}

/// `readText`: the preview, then the links and backlinks.
pub fn read_text(read: &Map<String, Value>) -> String {
    let s = |k: &str| read.get(k).and_then(Value::as_str).unwrap_or_default();
    let mut lines = vec![format!("{} ({})", s("path"), s("kind"))];
    if read.contains_key("supersededBy") {
        lines.push(format!("superseded by {}", s("supersededBy")));
    }
    match s("preview") {
        "markdown" => {
            let properties: Vec<(String, String)> = entries(&read["frontmatter"])
                .into_iter()
                .map(|(k, v)| {
                    (
                        k,
                        v.as_str().map_or_else(
                            || crate::shared::formats::js_json::compact(&v),
                            String::from,
                        ),
                    )
                })
                .collect();
            let rows: Vec<Vec<&str>> = properties
                .iter()
                .map(|(k, v)| vec![k.as_str(), v.as_str()])
                .collect();
            lines.extend(crate::cli::columns::columns(&rows));
            lines.extend([String::new(), trim_end(s("body")).to_owned(), String::new()]);
            let links = list(&read["links"]);
            lines.push(
                if links.is_empty() {
                    "links: none"
                } else {
                    "links:"
                }
                .into(),
            );
            let cells: Vec<[String; 3]> = links
                .iter()
                .map(|l| {
                    let to = match l["status"].as_str().unwrap_or_default() {
                        "resolved" => l["path"].as_str().unwrap_or_default().to_owned(),
                        "ambiguous" => l["candidates"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", "),
                        _ => String::new(),
                    };
                    [
                        l["status"].as_str().unwrap_or_default().to_owned(),
                        l["text"].as_str().unwrap_or_default().to_owned(),
                        to,
                    ]
                })
                .collect();
            let rows: Vec<Vec<&str>> = cells
                .iter()
                .map(|c| c.iter().map(String::as_str).collect())
                .collect();
            lines.extend(
                crate::cli::columns::columns(&rows)
                    .into_iter()
                    .map(|l| format!("  {l}")),
            );
        }
        "image" => lines.push(format!("an image, {}", s("type"))),
        "canvas" => {
            lines.push(format!("{} nodes, {} edges", read["nodes"], read["edges"]));
            for t in list(&read["texts"]) {
                lines.push(format!("- {}", text_or_json(t)));
            }
        }
        "base" => {
            if let Some(views) = read.get("views").and_then(Value::as_array) {
                let names: Vec<&str> = views.iter().filter_map(Value::as_str).collect();
                lines.push(format!("views: {}", names.join(", ")));
            }
            lines.push(trim_end(s("yaml")).to_owned());
        }
        _ => lines.push(format!("preview not available: {}", s("reason"))),
    }
    let backlinks = list(&read["backlinks"]);
    lines.push(
        if backlinks.is_empty() {
            "backlinks: none"
        } else {
            "backlinks:"
        }
        .into(),
    );
    for b in backlinks {
        lines.push(format!("  {}", text_or_json(b)));
    }
    lines.push(format!("open: {}", s("uri")));
    lines.join("\n")
}

/// An array's items, none of anything else.
fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// A template literal's `${value}`: a string as it is, anything else as JSON.
fn text_or_json(value: &Value) -> String {
    value.as_str().map_or_else(
        || crate::shared::formats::js_json::compact(value),
        String::from,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canvases_as_zod_reads_them() {
        let geo = r#""x":0,"y":0,"width":1,"height":1"#;
        let ok = format!(
            r#"{{"nodes":[{{"id":"a","type":"text","text":"t",{geo},"more":1}}],"edges":[]}}"#
        );
        let m = canvas_of(&ok).unwrap();
        assert_eq!(
            m["canvas"]["nodes"][0]
                .as_object()
                .unwrap()
                .keys()
                .next_back()
                .unwrap(),
            "text"
        );
        let dup = format!(
            r#"{{"nodes":[{{"id":"a","type":"group",{geo}}},{{"id":"a","type":"group",{geo}}}]}}"#
        );
        assert_eq!(canvas_of(&dup).unwrap()["canvas"], Value::Null);
        assert_eq!(
            canvas_of("").unwrap()["canvas"],
            json!({"nodes": [], "edges": []})
        );
        assert_eq!(canvas_of("null").unwrap()["preview"], "unsupported");
        let frac = r#"{"nodes":[{"id":"a","type":"group","x":0.5,"y":0,"width":1,"height":1}]}"#;
        assert_eq!(canvas_of(frac).unwrap()["canvas"], Value::Null);
    }
}
