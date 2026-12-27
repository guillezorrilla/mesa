//! Compare only cited paragraphs. Neither the snapshot filename nor a whole-page revision
//! belongs in the acknowledgement key: either can change without changing the requirement.
use super::{citation::Snapshot, hash};
use crate::sources::imports::snapshots::order;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Scan {
    latest: HashMap<(String, String), Value>,
    decisions: Vec<Value>,
    imported: HashMap<(String, String), (String, String)>,
    reviewed: HashSet<String>,
    checks: HashMap<(String, String), (String, bool)>,
}

impl Scan {
    pub fn raw(&mut self, path: &str, f: &Value) {
        let (Some(project), Some(url)) = (f["project"].as_str(), f["url"].as_str()) else {
            return;
        };
        if !f["fetched"].is_string() {
            return;
        }
        let row = json!({"snapshot":path,"fetched":f["fetched"]});
        let latest = self.latest.entry((project.into(), url.into())).or_default();
        if latest.is_null() || order(&row) > order(latest) {
            *latest = row;
        }
    }

    pub fn receipt(&mut self, f: &Value) {
        let (Some(project), Some(id)) = (f["project"].as_str(), f["id"].as_str()) else {
            return;
        };
        let out = &f["outputs"];
        if let Some(review) = out["review"].as_str() {
            self.reviewed.insert(review.to_owned());
        }
        let mut check = |url: &str, ok: bool| {
            let last = self.checks.entry((project.into(), url.into())).or_default();
            if id > last.0.as_str() {
                *last = (id.to_owned(), ok);
            }
        };
        for item in out["items"].as_array().into_iter().flatten() {
            if let Some(url) = item["url"]
                .as_str()
                .filter(|_| item["snapshot"].is_string())
            {
                check(url, true);
                let last = self
                    .imported
                    .entry((project.into(), url.into()))
                    .or_default();
                if id > last.0.as_str() {
                    *last = (
                        id.into(),
                        item["snapshot"].as_str().unwrap_or_default().into(),
                    );
                }
            }
        }
        for key in ["checkedUrls", "unavailable"] {
            for url in out[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                check(url, key == "checkedUrls");
            }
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

    pub fn pending(self, vault: &str) -> Vec<Value> {
        let mut reviews = Vec::new();
        let mut supported: Vec<Value> = Vec::new();
        for mut decision in self.decisions {
            let project = decision["project"].as_str().unwrap_or_default();
            let mut sources = Vec::new();
            let mut current = true;
            for cite in decision["citations"].as_array().into_iter().flatten() {
                let cited = Snapshot::cited(vault, project, cite);
                let before = cited.as_ref().map(|(s, n)| s.evidence(Some(*n)));
                let latest = cited.as_ref().and_then(|(s, _)| {
                    let key = (project.to_owned(), s.fields["url"].as_str()?.to_owned());
                    if self.checks.get(&key).is_some_and(|(_, ok)| !ok) {
                        return None;
                    }
                    // A lost latest file must not silently roll the comparison back.
                    if let Some((_, path)) = self.imported.get(&key)
                        && crate::vault::save::scope(vault, path) != Some(Ok(true))
                    {
                        return None;
                    }
                    let path = self.latest.get(&key)?["snapshot"].as_str()?;
                    let next = Snapshot::load(vault, project, path)?;
                    (next.fields["id"] == s.fields["id"]
                        && next.fields["source"] == s.fields["source"])
                        .then_some(next)
                });
                let (reason, after) = match (cited, latest) {
                    (Some((old, n)), Some(new)) => {
                        let was = old.passages();
                        let now = new.passages();
                        if now.contains(&was[n - 1]) {
                            sources.push(before);
                            continue;
                        }
                        let at = replacement(&was, n - 1, &now);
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
                        after["passage"]
                    ])
                    .to_string()
                    .as_bytes(),
                );
                if !self.reviewed.contains(&id) {
                    reviews.push(json!({
                        "id": id, "project": project, "path": decision["path"], "statement": decision["statement"],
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
                        "path": other["path"], "statement": other["statement"], "before": other["sources"][0],
                        "other": decision["path"], "otherStatement": decision["statement"], "after": decision["sources"][0]
                    }));
                }
            }
            supported.push(decision);
        }
        reviews
    }
}

/// Never present a surviving neighbour as the replacement for a deleted paragraph.
fn replacement(was: &[&str], at: usize, now: &[&str]) -> Option<usize> {
    let previous: HashSet<_> = was.iter().copied().collect();
    let candidates: Vec<_> = now
        .iter()
        .enumerate()
        .filter(|(_, p)| !previous.contains(*p))
        .collect();
    if candidates.len() == 1 && was.len() == now.len() {
        return Some(candidates[0].0 + 1);
    }
    let words = |s: &str| {
        crate::vault::reading::search::content_words(s)
            .into_iter()
            .collect::<HashSet<_>>()
    };
    let old = words(was[at]);
    candidates
        .into_iter()
        .map(|(i, p)| (i + 1, super::alike(&old, &words(p))))
        .filter(|(_, score)| *score >= super::BODY)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(n, _)| n)
}

/// Same subject and wording with different quantities or negation. Rationale is not a claim.
fn opposed(a: &Value, b: &Value) -> bool {
    let parts = |v: &Value| {
        let statement = v["statement"].as_str().unwrap_or_default().to_lowercase();
        let exact = super::exact(&statement);
        let subject = statement
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|w| !w.is_empty() && !exact.contains(*w) && *w != "do")
            .collect::<Vec<_>>()
            .join(" ");
        (subject, exact)
    };
    let (left, x) = parts(a);
    let (right, y) = parts(b);
    !left.is_empty()
        && left == right
        && x != y
        && a["title"].as_str().map(str::to_lowercase) == b["title"].as_str().map(str::to_lowercase)
}
