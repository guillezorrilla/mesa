//! packages/core/src/phone/serve/history.ts `phoneHistory`: the newest native conversations across
//! the shown projects, or the ones whose text holds a query, for the phone to adopt.

use serde_json::{Value, json};

/// How many conversations the phone lists.
const CONVERSATIONS: usize = 30;

/// A command's data, or its error: `unanswered` when this port does not answer it.
pub type Ran = Result<Value, Value>;

/// `phoneHistory` over `projects` (names, last session first), each one's `mesa history` and,
/// with `query`, `mesa history search`. A project whose read fails lists nothing, as core's
/// catch does; one this port does not answer is `Err`, never skipped.
pub fn phone_history(
    projects: &[String],
    query: Option<&str>,
    history: impl Fn(&str) -> Ran,
    search: impl Fn(&str, &str) -> Ran,
) -> Result<Value, String> {
    let unsure = |e: &Value| e["unanswered"] == true;
    let mut found: Vec<Value> = Vec::new();
    let mut partial = false;
    for name in projects {
        let listed = match history(name) {
            Ok(listed) => listed,
            Err(e) if unsure(&e) => {
                return Err(crate::sessions::host::client::js_string(&e["message"]));
            }
            Err(_) => continue,
        };
        let searched = match query.map(|q| search(name, q)) {
            None => None,
            Some(Ok(hits)) => Some(hits),
            Some(Err(e)) if unsure(&e) => {
                return Err(crate::sessions::host::client::js_string(&e["message"]));
            }
            Some(Err(_)) => continue,
        };
        let rows = listed["rows"].as_array().cloned().unwrap_or_default();
        // A hit names no session it is: the project's history does.
        let of = |agent: &Value, id: &Value, title: Value, at: &Value| {
            let row = rows.iter().find(|r| r["id"] == *id);
            let mut out = json!({"project": name, "agent": agent, "id": id});
            out["title"] = match row.map(|r| &r["name"]) {
                Some(n) if !n.is_null() => n.clone(),
                _ => title,
            };
            if crate::shared::formats::js_json::truthy(at) {
                out["at"] = at.clone();
            }
            if let Some(imported) = row
                .map(|r| &r["importedAs"])
                .filter(|v| crate::shared::formats::js_json::truthy(v))
            {
                out["importedAs"] = imported.clone();
            }
            out["elsewhere"] = json!(
                row.is_some_and(|r| crate::shared::formats::js_json::truthy(&r["heldElsewhere"]))
            );
            out
        };
        if let Some(searched) = searched {
            partial |= searched["truncated"] == true;
            for hit in searched["hits"].as_array().into_iter().flatten() {
                if !found.iter().any(|f| f["id"] == hit["id"]) {
                    let next = of(
                        &hit["agent"],
                        &hit["id"],
                        hit["excerpt"].clone(),
                        &hit["at"],
                    );
                    found.push(next);
                }
            }
        } else {
            let total = listed["total"].as_f64().unwrap_or(0.0);
            partial |= total > rows.len() as f64;
            for r in &rows {
                let id = r["id"].as_str().unwrap_or_default();
                let short: String = id.chars().take(8).collect();
                let next = of(
                    &r["agent"],
                    &r["id"],
                    json!(format!("Conversation {short}")),
                    &r["updatedAt"],
                );
                found.push(next);
            }
        }
        if query.is_some() && found.len() > CONVERSATIONS {
            break;
        }
    }
    // localeCompare of ISO times orders as their bytes do; another shape is not settled here.
    let at = |c: &Value| c["at"].as_str().unwrap_or_default().to_owned();
    if !found.iter().all(|c| iso(&at(c))) {
        return Err("mesa phone serve does not order these conversations in Rust yet".into());
    }
    found.sort_by_key(|c| std::cmp::Reverse(at(c)));
    let more = found.len() > CONVERSATIONS;
    found.truncate(CONVERSATIONS);
    Ok(json!({"conversations": found, "partial": partial || more}))
}

/// Empty, or `YYYY-MM-DDTHH:MM:SS.mmmZ`.
fn iso(at: &str) -> bool {
    let b = at.as_bytes();
    at.is_empty()
        || (b.len() == 24
            && b.iter().enumerate().all(|(i, c)| match i {
                4 | 7 => *c == b'-',
                10 => *c == b'T',
                13 | 16 => *c == b':',
                19 => *c == b'.',
                23 => *c == b'Z',
                _ => c.is_ascii_digit(),
            }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_newest_first_and_skips_failed_projects() {
        let history = |p: &str| -> Ran {
            match p {
                "a" => Ok(json!({"rows": [
                    {"agent": "claude", "id": "11111111-x", "updatedAt": "2026-12-01T10:00:00.000Z", "name": null},
                    {"agent": "codex", "id": "22222222-y", "updatedAt": "2026-12-03T10:00:00.000Z", "name": "Named", "importedAs": "abcd1234"}
                ], "total": 3})),
                "gone" => Err(json!({"message": "no such folder"})),
                _ => Ok(
                    json!({"rows": [{"agent": "claude", "id": "33333333-z", "heldElsewhere": true}], "total": 1}),
                ),
            }
        };
        let none = |_: &str, _: &str| -> Ran { unreachable!() };
        let names = ["a".to_owned(), "gone".to_owned(), "b".to_owned()];
        let got = phone_history(&names, None, history, none).unwrap();
        assert_eq!(got["partial"], true);
        let ids: Vec<&str> = got["conversations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["22222222-y", "11111111-x", "33333333-z"]);
        assert_eq!(got["conversations"][0]["title"], "Named");
        assert_eq!(got["conversations"][1]["title"], "Conversation 11111111");
        assert_eq!(got["conversations"][2]["elsewhere"], true);
        let unanswered =
            |_: &str| -> Ran { Err(json!({"message": "not here", "unanswered": true})) };
        assert!(phone_history(&names, None, unanswered, none).is_err());
    }
}
