//! Compare only cited paragraphs. Neither the snapshot filename nor a whole-page revision
//! belongs in the acknowledgement key: either can change without changing the requirement.
use super::{
    citation::Snapshot,
    hash,
    passage::{replacement, unchanged},
};
use crate::sources::imports::snapshots::{Latest, identity, order};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
struct Check {
    receipt: String,
    identity: Option<String>,
    last_seen: Option<String>,
}

#[derive(Default)]
pub(super) struct Scan {
    latest: HashMap<String, Latest>,
    decisions: Vec<Value>,
    imported: HashMap<(String, String), (String, String)>,
    reviewed: HashSet<String>,
    published: HashSet<String>,
    checks: HashMap<(String, String), Check>,
}

impl Scan {
    pub fn raw(&mut self, path: &str, f: &Value) {
        if let Some(project) = f["project"].as_str() {
            self.latest
                .entry(project.to_owned())
                .or_default()
                .consider(path, f);
        }
    }

    fn refreshed(&self, vault: &str, project: &str, old: &Snapshot) -> Option<Snapshot> {
        let key = identity(&old.fields)?;
        let row = self.latest.get(project)?.get(&key)?;
        let url = row["url"].as_str()?;
        if self
            .checks
            .get(&(project.into(), url.into()))
            .is_some_and(|check| {
                check.identity.as_ref() != Some(&key)
                    && check
                        .last_seen
                        .as_ref()
                        .is_none_or(|last| order(row) <= *last)
            })
        {
            return None;
        }
        let path = row["snapshot"].as_str()?;
        // Don't silently fall back when the file named by the last import is damaged.
        if let Some((_, recorded)) = self.imported.get(&(project.into(), key.clone()))
            && recorded != path
        {
            let latest = Snapshot::load(vault, project, recorded)?;
            if identity(&latest.fields)? != key {
                return None;
            }
            // Receipts order known publications even when local minutes repeat.
            if self.published.contains(path) {
                return Some(latest);
            }
        }
        let next = Snapshot::load(vault, project, path)?;
        (identity(&next.fields)? == key).then_some(next)
    }

    pub fn receipt(&mut self, f: &Value) {
        let (Some(project), Some(id)) = (f["project"].as_str(), f["id"].as_str()) else {
            return;
        };
        let out = &f["outputs"];
        if f["status"] == "ok"
            && let Some(review) = out["review"].as_str()
        {
            self.reviewed.insert(review.to_owned());
        }
        let mut check = |url: &str, checked: Option<String>| {
            let last = self.checks.entry((project.into(), url.into())).or_default();
            if id > last.receipt.as_str() {
                *last = Check {
                    receipt: id.to_owned(),
                    identity: checked,
                    last_seen: out["lastSeen"][url].as_str().map(str::to_owned),
                };
            }
        };
        for item in ["items", "checkedItems"]
            .iter()
            .flat_map(|key| out[*key].as_array().into_iter().flatten())
        {
            if let (Some(url), Some(key), Some(path)) = (
                item["url"].as_str(),
                identity(item),
                item["snapshot"].as_str(),
            ) {
                check(url, Some(key.clone()));
                self.published.insert(path.to_owned());
                let last = self.imported.entry((project.into(), key)).or_default();
                if id >= last.0.as_str() {
                    *last = (id.into(), path.into());
                }
            }
        }
        for url in out["unavailable"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            check(url, None);
        }
    }

    pub fn decision(&mut self, path: &str, fields: &Value, body: &str, title: &str) {
        let statement = body
            .split("\n## Rationale")
            .next()
            .unwrap_or(body)
            .trim_start();
        let statement = if statement.starts_with("# ") {
            statement.split_once('\n').map_or("", |(_, s)| s.trim())
        } else {
            statement
        };
        self.decisions.push(json!({
            "path": path, "project": fields["project"], "title": title, "statement": statement,
            "citations": fields["citations"], "version": hash(body.as_bytes())
        }));
    }

    pub fn pending(mut self, vault: &str) -> Vec<Value> {
        let mut reviews = Vec::new();
        let mut supported: Vec<Value> = Vec::new();
        for mut decision in std::mem::take(&mut self.decisions) {
            let project = decision["project"].as_str().unwrap_or_default();
            let mut sources = Vec::new();
            let mut current = true;
            for cite in decision["citations"].as_array().into_iter().flatten() {
                let cited = Snapshot::cited(vault, project, cite);
                let before = cited.as_ref().map_or_else(
                    || super::citation::unavailable(cite),
                    |(s, n)| s.evidence(Some(*n)),
                );
                let latest = cited
                    .as_ref()
                    .and_then(|(s, _)| self.refreshed(vault, project, s));
                // A later outage after a successful check is a new event.
                let last_success = cited.as_ref().and_then(|(s, _)| {
                    self.imported
                        .get(&(project.into(), identity(&s.fields)?))
                        .map(|(id, _)| id)
                });
                let (reason, after) = match (cited, latest) {
                    (Some((old, n)), Some(new)) => {
                        let was = old.passages();
                        let now = new.passages();
                        if unchanged(&was, n - 1, &now) {
                            sources.push(before);
                            continue;
                        }
                        let at = replacement(&was, n - 1, &now);
                        // Prose reflow alone does not change a requirement. Keep code and tables literal.
                        let cited = was[n - 1];
                        if let Some(i) = at
                            && normalized(cited) == normalized(now[i - 1])
                        {
                            sources.push(before);
                            continue;
                        }
                        (
                            if at.is_some() { "changed" } else { "missing" },
                            new.evidence(at),
                        )
                    }
                    _ => ("unknown", Value::Null),
                };
                current = false;
                let id = hash(
                    json!([
                        project,
                        decision["path"],
                        decision["version"],
                        cite,
                        reason,
                        before["unavailable"],
                        (reason == "unknown").then_some(last_success),
                        after["passage"].as_str().map(normalized)
                    ])
                    .to_string()
                    .as_bytes(),
                );
                if !self.reviewed.contains(&id) {
                    reviews.push(json!({
                        "id": id, "project": project, "path": decision["path"], "title":decision["title"], "statement": decision["statement"],
                        "reason": reason, "before": before, "after": after
                    }));
                }
            }
            if !current || sources.is_empty() {
                continue;
            }
            decision["sources"] = json!(sources);
            let project = decision["project"].as_str().unwrap_or_default();
            for other in &supported {
                if other["project"] != project || !opposed(other, &decision) {
                    continue;
                }
                let id = hash(json!([other, decision]).to_string().as_bytes());
                if !self.reviewed.contains(&id) {
                    reviews.push(json!({
                        "id": id, "project": project, "reason": "contradiction",
                        "title":other["title"], "otherTitle":decision["title"], "path": other["path"], "statement": other["statement"], "before": other["sources"][0],
                        "other": decision["path"], "otherStatement": decision["statement"], "after": decision["sources"][0]
                    }));
                }
            }
            supported.push(decision);
        }
        reviews
    }
}

fn normalized(text: &str) -> String {
    if text.contains(['`', '|', '\t']) || text.contains("  ") {
        text.to_owned()
    } else {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

/// Same subject and wording with different quantities or negation. Rationale is not a claim.
fn opposed(a: &Value, b: &Value) -> bool {
    if a["title"].as_str().map(str::to_lowercase) != b["title"].as_str().map(str::to_lowercase) {
        return false;
    }
    let parts = |v: &Value| {
        let statement = v["statement"].as_str().unwrap_or_default().to_lowercase();
        let negative: Vec<_> = statement
            .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
            .filter(|w| !w.is_empty())
            .enumerate()
            .filter_map(|(i, word)| {
                word.strip_prefix('-')
                    .is_some_and(|rest| rest.starts_with(char::is_numeric))
                    .then_some(i)
            })
            .collect();
        let words: Vec<_> = statement
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|w| !w.is_empty() && *w != "do")
            .map(str::to_owned)
            .collect();
        let subject: Vec<_> = words
            .iter()
            .map(|w| w.trim_start_matches(char::is_numeric).to_owned())
            .filter(|w| !matches!(w.as_str(), "" | "no" | "not" | "never"))
            .collect();
        ((words, negative), subject)
    };
    let (x, left) = parts(a);
    let (y, right) = parts(b);
    !left.is_empty() && left == right && x != y
}
