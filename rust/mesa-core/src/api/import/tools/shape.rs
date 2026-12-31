//! The pieces of a Postman collection each reader puts together.
use super::{Found, Value, json, postman, text};
use crate::api::sensitive;
use serde_json::Map;

pub(super) fn collection(
    id: &str,
    name: &str,
    description: &str,
    variables: Vec<Value>,
    item: Vec<Value>,
) -> Value {
    json!({"info":{"_postman_id":id,"name":name,"description":description},
        "variable":variables,"item":item})
}

/// A row in Postman's shape.
pub(super) fn row(key: &str, value: &str, enabled: bool) -> Value {
    json!({"key":key,"value":value,"disabled":!enabled})
}

/// Headers a folder or a test plan adds, unless the request sets the same one.
pub(super) fn headers(above: &[Value], own: &[Value]) -> Vec<Value> {
    let set = |row: &&Value| {
        !own.iter().any(|mine| {
            mine["disabled"] != true && text(&mine["key"]).eq_ignore_ascii_case(text(&row["key"]))
        })
    };
    above.iter().filter(set).chain(own).cloned().collect()
}

/// Charge what a request repeats before it is built. The reader reports the limit.
pub(super) fn fits(found: &mut Found, url: &str, headers: &[Value]) -> bool {
    let bytes = headers
        .iter()
        .map(|row| text(&row["key"]).len() + text(&row["value"]).len())
        .sum::<usize>();
    let fits = found.budget.request(url.len() + bytes);
    if let Err(error) = &fits {
        found.over = Some(error.clone());
    }
    fits.is_ok()
}

/// Put a request's own variables where it uses them. Mesa has no variables of one request.
pub(super) fn fill(text: &str, own: &[Value]) -> (String, bool) {
    let mut out = text.to_owned();
    for row in own {
        let (key, value) = (self::text(&row["key"]), self::text(&row["value"]));
        let private = row["type"] == "secret" || sensitive(key);
        let used = format!("{{{{{key}}}}}");
        let grown = out.matches(&used).count().saturating_mul(value.len());
        if !private && !value.is_empty() && grown < 1 << 20 {
            out = out.replace(&used, value);
        }
    }
    (out, false)
}

/// Write the query rows into the URL. The text holds only the rows that are on.
fn address(base: &str, query: &[Value]) -> Value {
    let on: Vec<String> = query
        .iter()
        .filter(|row| row["disabled"] != true)
        .map(|row| {
            let (key, value) = (text(&row["key"]), text(&row["value"]));
            format!("{}={}", postman::field(key), postman::field(value))
        })
        .collect();
    if on.is_empty() && query.is_empty() {
        return json!({"raw":base});
    }
    let (path, fragment) = base.split_once('#').map_or((base, ""), |(p, f)| (p, f));
    let join = match path.split_once('?') {
        None => "?",
        Some((_, "")) => "",
        Some(_) => "&",
    };
    let mut raw = path.to_owned();
    if !on.is_empty() {
        raw = format!("{raw}{join}{}", on.join("&"));
    }
    if !fragment.is_empty() {
        raw = format!("{raw}#{fragment}");
    }
    // Rows can stand beside the text only when they are the whole query.
    if join == "?" {
        json!({"raw":raw,"query":query})
    } else {
        json!({"raw":raw})
    }
}

pub(super) fn raw_body(text: &str, media: &str) -> Value {
    let language = ["json", "xml", "html", "javascript"]
        .into_iter()
        .find(|kind| media.contains(kind))
        .unwrap_or("text");
    json!({"mode":"raw","raw":text,"options":{"raw":{"language":language}}})
}

/// A sign-in by its Postman name. A kind Postman lacks still blocks the send until one is chosen.
pub(super) fn sign_in(kind: &str, fields: Value) -> Value {
    let mut auth = Map::new();
    auth.insert("type".into(), json!(kind));
    auth.insert(kind.into(), fields);
    Value::Object(auth)
}

/// Source text of another tool. The translator refuses it, so the request asks for review first.
pub(super) fn script(stage: &str, source: &str) -> Value {
    json!({"listen":stage,"script":{"exec":source}})
}

/// The one check every tool has.
pub(super) fn status_test(code: &str) -> Value {
    script(
        "test",
        &format!(
            "pm.test(\"Status is {code}\", function () {{ pm.response.to.have.status({code}); }});"
        ),
    )
}

pub(super) fn status_code(text: &str) -> Option<&str> {
    let text = text.trim();
    (text.len() == 3 && text.starts_with(['1', '2', '3', '4', '5']))
        .then_some(text)
        .filter(|text| text.bytes().all(|b| b.is_ascii_digit()))
}

/// Rewrite every text below a value. The callback says whether it met something only the tool runs.
pub(super) fn rewrite(value: &mut Value, change: &impl Fn(&str) -> (String, bool)) -> bool {
    match value {
        Value::String(text) => {
            let (next, computed) = change(text);
            *text = next;
            computed
        }
        Value::Array(rows) => rows
            .iter_mut()
            .fold(false, |c, row| rewrite(row, change) | c),
        Value::Object(fields) => fields
            .values_mut()
            .fold(false, |c, field| rewrite(field, change) | c),
        _ => false,
    }
}

/// Finish an item: its variables, then its URL, as an encoded value no longer shows a variable.
/// It waits for review when the tool computes a value.
pub(super) fn finish(item: &mut Value, own: &[Value], change: &impl Fn(&str) -> (String, bool)) {
    if rewrite(&mut item["request"], change) {
        let computed = script(
            "prerequest",
            "This request uses a value the other tool computes.",
        );
        match &mut item["event"] {
            Value::Array(events) => events.push(computed),
            events => *events = json!([computed]),
        }
    }
    if !own.is_empty() {
        rewrite(&mut item["request"], &|text| fill(text, own));
    }
    let url = &mut item["request"]["url"];
    let rows = url["query"].take();
    let written = address(
        text(&url["raw"]),
        rows.as_array().map_or(&[], Vec::as_slice),
    );
    url["raw"] = written["raw"].clone();
    url["query"] = written["query"].clone();
}

/// Replace each `open name close` by a Mesa variable. The callback names it, or None if computed.
pub(super) fn variables(
    text: &str,
    open: &str,
    close: &str,
    name: impl Fn(&str) -> Option<String>,
) -> (String, bool) {
    let (mut out, mut rest, mut computed) = (String::new(), text, false);
    while let Some((before, after)) = rest.split_once(open)
        && let Some((inside, next)) = after.split_once(close)
    {
        out.push_str(before);
        match name(inside.trim()) {
            Some(name) => out.push_str(&format!("{{{{{name}}}}}")),
            None => {
                computed = true;
                out.push_str(&format!("{open}{inside}{close}"));
            }
        }
        rest = next;
    }
    (out + rest, computed)
}

/// A plain variable name, as Mesa accepts it.
pub(super) fn plain(name: &str) -> Option<String> {
    (!name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "_-.".contains(c)))
    .then(|| name.to_owned())
}
