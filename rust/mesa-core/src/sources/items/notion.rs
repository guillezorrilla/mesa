//! Notion items (sources/notion-page.ts, notion-markdown.ts, notion-properties.ts): a page or a
//! database row fetched as an item, its properties listed above its content from Notion's
//! page-as-Markdown endpoint, its links to other items made Markdown links. A property value JS
//! would print its own way (or throw on) is `None`, the original's.

use serde_json::Value;

use crate::shared::formats::schema::js_trim;
use crate::sources::calls::notion;
use crate::sources::fetch::Got;
use crate::sources::items::links::{Item, ItemRef};
use crate::tickets::jira::got;

/// The tags `LINKS` makes links of, in its alternation's order.
const LINK_TAGS: [&str; 5] = [
    "page",
    "database",
    "mention-page",
    "mention-database",
    "mention-data-source",
];

fn word(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `<tag\b` at `at` (just past the `<`): where the tag name ends.
fn tag_end(text: &str, at: usize, tag: &str) -> Option<usize> {
    let end = at + tag.len();
    (text[at..].starts_with(tag) && !word(text[end..].chars().next())).then_some(end)
}

/// One `LINKS` match from the `<` at `lt`: its end, and the link it becomes.
fn link_at(text: &str, lt: usize) -> Option<(usize, String)> {
    for tag in LINK_TAGS {
        let Some(start) = tag_end(text, lt + 1, tag) else {
            continue;
        };
        // `[^>]*?\burl="`: each `url="` before the tag's first `>`, preceded by a non-word.
        let limit = text[start..].find('>').map_or(text.len(), |g| start + g);
        let mut j = start;
        while j < limit {
            let before = text[..j].chars().next_back();
            if text[j..].starts_with("url=\"") && !word(before) {
                let value_at = j + 5;
                if let Some(q) = text[value_at..].find('"') {
                    let url = &text[value_at..value_at + q];
                    if let Some(g) = text[value_at + q + 1..].find('>') {
                        let body_at = value_at + q + 1 + g + 1;
                        let close = format!("</{tag}>");
                        if let Some(c) = text[body_at..].find(&close) {
                            let title = js_trim(&text[body_at..body_at + c]);
                            let title = if !title.is_empty() {
                                title.to_owned()
                            } else if tag.contains("database") || tag.contains("data-source") {
                                "Untitled database".to_owned()
                            } else if tag.contains("page") {
                                "Untitled page".to_owned()
                            } else {
                                url.to_owned()
                            };
                            return Some((body_at + c + close.len(), format!("[{title}]({url})")));
                        }
                    }
                }
            }
            j += text[j..].chars().next().map_or(1, char::len_utf8);
        }
    }
    None
}

/// One `PEOPLE` match from the `<` at `lt`: its end, and `@name`.
fn person_at(text: &str, lt: usize) -> Option<(usize, String)> {
    let start = tag_end(text, lt + 1, "mention-user")?;
    let body_at = start + text[start..].find('>')? + 1;
    let close = "</mention-user>";
    let c = text[body_at..].find(close)?;
    Some((
        body_at + c + close.len(),
        format!("@{}", js_trim(&text[body_at..body_at + c])),
    ))
}

/// A global replace of what `at` matches at each `<`.
fn replace(text: &str, at: impl Fn(&str, usize) -> Option<(usize, String)>) -> String {
    let mut out = String::new();
    let mut i = 0;
    while let Some(lt) = text[i..].find('<').map(|n| i + n) {
        out.push_str(&text[i..lt]);
        match at(text, lt) {
            Some((end, with)) => {
                out.push_str(&with);
                i = end;
            }
            None => {
                out.push('<');
                i = lt + 1;
            }
        }
    }
    out.push_str(&text[i..]);
    out
}

/// `notionMarkdown`: links to other items as Markdown links, people as `@name`, empty blocks
/// gone, trimmed. `None` for line breaks other than `\n`, which `^` reads apart.
pub fn markdown(text: &str) -> Option<String> {
    if text.contains(['\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    let linked = replace(text, link_at);
    let named = replace(&linked, person_at);
    // `^[ \t]*<empty-block\/>[ \t]*\n?` on each line.
    let mut out = String::new();
    let mut lines = named.split('\n').peekable();
    while let Some(line) = lines.next() {
        let more = lines.peek().is_some();
        let blank = |s: &str| s.trim_start_matches([' ', '\t']).len();
        let rest = &line[line.len() - blank(line)..];
        if let Some(after) = rest.strip_prefix("<empty-block/>") {
            let after = after.trim_start_matches([' ', '\t']);
            out.push_str(after);
            if more && !after.is_empty() {
                out.push('\n');
            }
            continue;
        }
        out.push_str(line);
        if more {
            out.push('\n');
        }
    }
    Some(js_trim(&out).to_owned())
}

/// `String(v)` for what Rust prints as JS does: a string, a number, a boolean.
fn string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(_) => Some(crate::shared::formats::js_json::compact(
            &crate::shared::formats::js_json::normalize(v),
        )),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// `plain`: rich text as one string, anything else as none.
pub(crate) fn plain(text: &Value) -> Option<String> {
    let Some(parts) = text.as_array() else {
        return Some(String::new());
    };
    let mut out = String::new();
    for part in parts {
        match part.get("plain_text") {
            None | Some(Value::Null) => {}
            Some(v) => out.push_str(&string(v)?),
        }
    }
    Some(out)
}

/// A text the caller trims: `Some(None)` for none, `None` for one JS would not trim.
fn text_value(v: &Value) -> Option<Option<String>> {
    match v {
        Value::Null => Some(None),
        Value::String(s) => Some(Some(s.clone())),
        _ => None,
    }
}

/// `named`: an option's or a person's `name`.
fn named(v: &Value) -> Option<Option<String>> {
    if !v.is_object() {
        return Some(None);
    }
    match v.get("name") {
        None => Some(None),
        Some(name) => text_value(name),
    }
}

/// `date`: a start, and its end when it has one.
fn date(v: &Value) -> Option<Option<String>> {
    let start = &v["start"];
    if !crate::shared::formats::js_json::truthy(start) {
        return Some(None);
    }
    let start = start.as_str()?;
    let end = &v["end"];
    Some(Some(if crate::shared::formats::js_json::truthy(end) {
        format!("{start} to {}", end.as_str()?)
    } else {
        start.to_owned()
    }))
}

/// `valueText`: a property's value as one line; `Some(None)` when it shows none.
fn value_text(property: &Value) -> Option<Option<String>> {
    let kind = property["type"].as_str()?;
    let value = property.get(kind);
    let v = value.unwrap_or(&Value::Null);
    Some(match kind {
        "title" | "rich_text" => Some(plain(v)?),
        "number" => match value {
            None => Some("undefined".to_owned()),
            Some(Value::Null) => None,
            Some(n) => Some(string(n)?),
        },
        "checkbox" | "boolean" => Some(
            if crate::shared::formats::js_json::truthy(v) {
                "Yes"
            } else {
                "No"
            }
            .to_owned(),
        ),
        "select" | "status" | "created_by" | "last_edited_by" => named(v)?,
        "multi_select" | "people" | "files" => match v.as_array() {
            None => None,
            Some(all) => {
                let mut names = Vec::new();
                for item in all {
                    if let Some(name) = named(item)?
                        && !name.is_empty()
                    {
                        names.push(name);
                    }
                }
                Some(names.join(", "))
            }
        },
        "date" => date(v)?,
        "string" | "url" | "email" | "phone_number" | "created_time" | "last_edited_time" => {
            text_value(v)?
        }
        "unique_id" => match &v["number"] {
            Value::Null => None,
            n => {
                let prefix = &v["prefix"];
                let prefix = if crate::shared::formats::js_json::truthy(prefix) {
                    format!("{}-", prefix.as_str()?)
                } else {
                    String::new()
                };
                Some(format!("{prefix}{}", string(n)?))
            }
        },
        "formula" => {
            if !crate::shared::formats::js_json::truthy(v) {
                None
            } else if v["type"] == "date" {
                date(&v["date"])?
            } else {
                v["type"].as_str()?;
                value_text(v)?
            }
        }
        "relation" => match v.as_array() {
            Some(all) if !all.is_empty() => Some(format!(
                "{} linked page{}",
                all.len(),
                if all.len() == 1 { "" } else { "s" }
            )),
            _ => None,
        },
        _ => None,
    })
}

/// `propertyLines`: a row's properties but its title, `- <name>: <value>` each, empty ones out.
fn property_lines(properties: &serde_json::Map<String, Value>) -> Option<Vec<String>> {
    let mut lines = Vec::new();
    for (name, property) in properties {
        if property["type"] == "title" {
            continue;
        }
        if let Some(value) = value_text(property)? {
            let value = js_trim(&value);
            if !value.is_empty() {
                lines.push(format!("- {name}: {value}"));
            }
        }
    }
    Some(lines)
}

/// notion-page.ts `notionPage`: page `r` (or a database row) as an item; none when unchanged
/// since `previous` (its `last_edited_time`).
pub fn page(
    s: &crate::sources::fetch::Sources,
    r: &ItemRef,
    previous: Option<&str>,
) -> Got<Option<Item>> {
    let what = format!("Notion page {}", r.id);
    let page = got!(notion(s, &format!("/pages/{}", r.id), &what, None, |p| {
        let parent_ok = p.get("parent").is_none_or(|x| {
            x.is_null()
                || (x.is_object()
                    && x["type"].is_string()
                    && x.get("database_id").is_none_or(Value::is_string))
        });
        p.is_object()
            && parent_ok
            && p["properties"]
                .as_object()
                .is_some_and(|all| all.values().all(|v| v.is_object() && v["type"].is_string()))
            && p.get("last_edited_time").is_none_or(Value::is_string)
    }));
    let edited = page["last_edited_time"].as_str().filter(|e| !e.is_empty());
    if edited.is_some() && edited == previous {
        return Some(Ok(None));
    }
    let content = got!(notion(
        s,
        &format!("/pages/{}/markdown", r.id),
        &format!("{what}'s content"),
        None,
        |b| b.is_object()
            && b["markdown"].is_string()
            && b.get("truncated").is_none_or(Value::is_boolean)
    ));
    let properties = page["properties"].as_object()?;
    // Object.entries puts index-like keys first: an order serde keeps apart is the original's.
    if !crate::shared::formats::js_json::ordered(&page["properties"]) {
        return None;
    }
    let row = ["data_source_id", "database_id"]
        .contains(&page["parent"]["type"].as_str().unwrap_or_default());
    let mut sections = Vec::new();
    if row {
        sections.push(property_lines(properties)?.join("\n"));
    }
    sections.push(markdown(content["markdown"].as_str()?)?);
    if content["truncated"] == true {
        sections
            .push("_Notion cut this page short: it is longer than one read returns._".to_owned());
    }
    sections.retain(|s| !s.is_empty());
    let title = match properties.values().find(|p| p["type"] == "title") {
        Some(p) => plain(&p["title"])?,
        None => String::new(),
    };
    Some(Ok(Some(Item {
        title: if title.is_empty() {
            "Untitled".to_owned()
        } else {
            title
        },
        markdown: sections.join("\n\n"),
        revision: edited.map(str::to_owned),
    })))
}

#[cfg(test)]
mod tests {
    use super::markdown;

    #[test]
    fn links_people_and_empty_blocks_as_notion_markdown_does() {
        let text = "  <empty-block/>  \nSee <page url=\"https://n/1\">  Plan </page> and <mention-database id=\"x\" url=\"https://n/2\"></mention-database>\n<mention-user id=\"u\"> Ada </mention-user>\n<empty-block/>x\n<pages url=\"u\">no</pages>\n";
        assert_eq!(
            markdown(text).unwrap(),
            "See [Plan](https://n/1) and [Untitled database](https://n/2)\n@Ada\nx\n<pages url=\"u\">no</pages>"
        );
    }
}
