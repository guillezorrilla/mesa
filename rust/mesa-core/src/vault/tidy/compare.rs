//! Compare only cited paragraphs. Neither the snapshot filename nor a whole-page revision
//! belongs in the acknowledgement key: either can change without changing the requirement.
use super::{citation::Snapshot, hash};
use crate::sources::imports::snapshots::{Latest, identity};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
struct Check {
    receipt: String,
    identity: Option<String>,
}

#[derive(Default)]
pub(super) struct Scan {
    latest: HashMap<String, Latest>,
    decisions: Vec<Value>,
    imported: HashMap<(String, String), (String, String)>,
    reviewed: HashSet<String>,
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
            .is_some_and(|check| check.identity.as_ref() != Some(&key))
        {
            return None;
        }
        let path = row["snapshot"].as_str()?;
        // Don't silently fall back when the file named by the last import is damaged.
        if let Some((_, recorded)) = self.imported.get(&(project.into(), key.clone()))
            && recorded != path
            && identity(&Snapshot::load(vault, project, recorded)?.fields)? != key
        {
            return None;
        }
        let next = Snapshot::load(vault, project, path)?;
        (identity(&next.fields)? == key).then_some(next)
    }

    pub fn receipt(&mut self, f: &Value) {
        let (Some(project), Some(id)) = (f["project"].as_str(), f["id"].as_str()) else {
            return;
        };
        let out = &f["outputs"];
        if let Some(review) = out["review"].as_str() {
            self.reviewed.insert(review.to_owned());
        }
        let mut check = |url: &str, checked: Option<String>| {
            let last = self.checks.entry((project.into(), url.into())).or_default();
            if id > last.receipt.as_str() {
                *last = Check {
                    receipt: id.to_owned(),
                    identity: checked,
                };
            }
        };
        for item in out["items"].as_array().into_iter().flatten() {
            if let (Some(url), Some(key), Some(path)) = (
                item["url"].as_str(),
                identity(item),
                item["snapshot"].as_str(),
            ) {
                check(url, Some(key.clone()));
                let last = self.imported.entry((project.into(), key)).or_default();
                if id > last.0.as_str() {
                    *last = (id.into(), path.into());
                }
            }
        }
        for item in out["checkedItems"].as_array().into_iter().flatten() {
            if let Some(url) = item["url"].as_str() {
                check(url, identity(item));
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
                let (reason, after) = match (cited, latest) {
                    (Some((old, n)), Some(new)) => {
                        let was = old.passages();
                        let now = new.passages();
                        if unchanged(&was, n - 1, &now) {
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
                        before["unavailable"],
                        after["passage"]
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

/// A unique paragraph may move. If identical text occurs twice, check the selected
/// occurrence against its neighbours instead of accepting the other occurrence.
fn unchanged(was: &[&str], at: usize, now: &[&str]) -> bool {
    let text = was[at];
    if was.iter().filter(|p| **p == text).count() == 1 {
        return now.contains(&text);
    }
    let mut start = 0;
    let mut end = now.len();
    for offset in [-1, 1] {
        let Some(anchor) = at.checked_add_signed(offset).and_then(|i| was.get(i)) else {
            continue;
        };
        if *anchor == text || was.iter().filter(|p| *p == anchor).count() != 1 {
            continue;
        }
        let mut hits = now.iter().enumerate().filter(|(_, p)| *p == anchor);
        if let Some((i, _)) = hits.next()
            && hits.next().is_none()
        {
            if offset < 0 {
                start = i + 1;
            } else if i >= start {
                end = i;
            }
        }
    }
    if start != 0 || end != now.len() {
        // A moved section ends at the next surviving neighbour, even when
        // the cited paragraph used to be the very last one.
        let old: HashSet<_> = was.iter().copied().collect();
        return now[start..end].iter().find(|p| old.contains(**p)) == Some(&text);
    }
    now.get(at) == Some(&text)
        && was.iter().filter(|p| **p == text).count() == now.iter().filter(|p| **p == text).count()
}

/// Never present a surviving neighbour as the replacement for a deleted paragraph.
fn replacement(was: &[&str], at: usize, now: &[&str]) -> Option<usize> {
    let mut previous = HashMap::new();
    for p in was {
        *previous.entry(*p).or_insert(0usize) += 1;
    }
    let mut counts = HashMap::new();
    for p in now {
        *counts.entry(*p).or_insert(0usize) += 1;
    }
    // A replacement can repeat wording that another section already used.
    let candidates: Vec<_> = now
        .iter()
        .enumerate()
        .filter(|(_, p)| counts[**p] > previous.get(**p).copied().unwrap_or(0))
        .collect();
    let fallback = (was.len() == now.len()
        && candidates.iter().any(|(i, _)| *i == at)
        && (candidates.len() == 1 || previous.contains_key(now[at])))
    .then_some(at + 1);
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
        .max_by(|a, b| {
            a.1.total_cmp(&b.1)
                .then_with(|| b.0.abs_diff(at + 1).cmp(&a.0.abs_diff(at + 1)))
        })
        .map(|(n, _)| n)
        .or(fallback)
}

/// Same subject and wording with different quantities or negation. Rationale is not a claim.
fn opposed(a: &Value, b: &Value) -> bool {
    if a["title"].as_str().map(str::to_lowercase) != b["title"].as_str().map(str::to_lowercase) {
        return false;
    }
    let parts = |v: &Value| {
        let statement = v["statement"].as_str().unwrap_or_default().to_lowercase();
        statement
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|w| !w.is_empty() && *w != "do")
            .map(str::to_owned)
            .partition::<Vec<_>, _>(|w| {
                matches!(w.as_str(), "no" | "not" | "never") || w.chars().all(char::is_numeric)
            })
    };
    let (x, left) = parts(a);
    let (y, right) = parts(b);
    !left.is_empty() && left == right && x != y
}
