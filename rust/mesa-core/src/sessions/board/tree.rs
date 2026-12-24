//! Board rows as the CLI lists them: children under their parents, and the table.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use crate::sessions::board::pull_requests::branch_of;

/// sessionTree: children under their parent by their subtree's peak attention, each with its depth.
pub fn tree(rows: Vec<Value>) -> Vec<Value> {
    let ids: Vec<String> = rows
        .iter()
        .map(|r| r["id"].as_str().unwrap_or_default().to_owned())
        .collect();
    let parent_of = |r: &Value| {
        let p = r["parentNow"].as_str()?;
        (p != r["id"].as_str()? && ids.iter().any(|i| i == p)).then(|| p.to_owned())
    };
    let mut kids: HashMap<String, Vec<usize>> = HashMap::new();
    let mut tops = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        match parent_of(row) {
            Some(p) => kids.entry(p).or_default().push(i),
            None => tops.push(i),
        }
    }
    let mut peak: HashMap<usize, f64> = HashMap::new();
    fn peak_of(
        i: usize,
        rows: &[Value],
        ids: &[String],
        kids: &HashMap<String, Vec<usize>>,
        peak: &mut HashMap<usize, f64>,
    ) -> f64 {
        if let Some(known) = peak.get(&i) {
            return *known;
        }
        let own = rows[i]["attention"].as_f64().unwrap_or(0.0);
        peak.insert(i, own);
        let mut top = own;
        for &k in kids.get(&ids[i]).map(Vec::as_slice).unwrap_or_default() {
            top = top.max(peak_of(k, rows, ids, kids, peak));
        }
        peak.insert(i, top);
        top
    }
    let mut out = Vec::new();
    let mut placed = HashSet::new();
    #[allow(clippy::too_many_arguments)]
    fn place(
        i: usize,
        depth: usize,
        rows: &[Value],
        ids: &[String],
        kids: &HashMap<String, Vec<usize>>,
        peak: &mut HashMap<usize, f64>,
        placed: &mut HashSet<usize>,
        out: &mut Vec<Value>,
    ) {
        if !placed.insert(i) {
            return;
        }
        let mut row = rows[i].clone();
        row["depth"] = json!(depth);
        out.push(row);
        let mut group = kids.get(&ids[i]).cloned().unwrap_or_default();
        let peaks: Vec<f64> = group
            .iter()
            .map(|&k| peak_of(k, rows, ids, kids, peak))
            .collect();
        let mut order: Vec<usize> = (0..group.len()).collect();
        order.sort_by(|&a, &b| {
            peaks[b]
                .partial_cmp(&peaks[a])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        group = order.into_iter().map(|o| group[o]).collect();
        for k in group {
            place(k, depth + 1, rows, ids, kids, peak, placed, out);
        }
    }
    let peaks: Vec<f64> = tops
        .iter()
        .map(|&t| peak_of(t, &rows, &ids, &kids, &mut peak))
        .collect();
    let mut order: Vec<usize> = (0..tops.len()).collect();
    order.sort_by(|&a, &b| {
        peaks[b]
            .partial_cmp(&peaks[a])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for o in order {
        place(
            tops[o],
            0,
            &rows,
            &ids,
            &kids,
            &mut peak,
            &mut placed,
            &mut out,
        );
    }
    for i in 0..rows.len() {
        place(i, 0, &rows, &ids, &kids, &mut peak, &mut placed, &mut out);
    }
    out
}

/// The CLI's text for the rows: one line each, its columns aligned.
pub fn text(rows: &[Value], archived: bool) -> Option<String> {
    let mut cells: Vec<Vec<String>> = Vec::new();
    for s in rows {
        let name = if s["managed"] == false {
            s["id"].as_str()?.to_owned()
        } else {
            crate::sessions::record::store::label(s.as_object()?)
        };
        let indent = "  ".repeat(s["depth"].as_u64().unwrap_or(0) as usize);
        // A foreign row's folder may be in no project.
        let project = s["project"].as_str().unwrap_or_default();
        let project_label = crate::sessions::record::store::project_label(project);
        let place = match branch_of(s) {
            Some(branch) => format!("{project_label} ({branch})"),
            None if !project.is_empty() => project_label.to_owned(),
            None => "-".into(),
        };
        let agent = s["agent"].as_str()?;
        let agent = if s["kind"] == "run" {
            format!("{agent} (run)")
        } else {
            agent.to_owned()
        };
        let state = s["lastState"]["state"].as_str()?;
        let state = if s["unread"] == true {
            format!("{state} (unread)")
        } else {
            state.to_owned()
        };
        let confidence = s["lastState"]["confidence"].as_f64()?;
        let context = match s["context"]["used"].as_f64() {
            Some(used) => format!("ctx {}%", js_round(used.clamp(0.0, 100.0))),
            None => "ctx -".into(),
        };
        let seconds = s["runningSeconds"].as_i64()?;
        let last = if s["managed"] != true {
            "not managed by mesa".to_owned()
        } else if archived && s["archivedAt"].is_string() {
            format!("archived {}", s["archivedAt"].as_str()?)
        } else if state == "queued" {
            format!("waiting on {}", s["after"].as_str().unwrap_or("undefined"))
        } else {
            s["lastOutput"].as_str().unwrap_or_default().to_owned()
        };
        cells.push(vec![
            format!("{indent}{name}"),
            place,
            agent,
            state,
            format!("{}%", js_round(confidence * 100.0)),
            crate::shared::formats::js_json::to_fixed(s["attention"].as_f64()?, 2),
            context,
            duration(seconds as f64),
            last,
        ]);
    }
    let rows: Vec<Vec<&str>> = cells
        .iter()
        .map(|c| c.iter().map(String::as_str).collect())
        .collect();
    Some(crate::cli::columns::columns(&rows).join("\n"))
}

/// Math.round: the nearest whole number, a half up.
fn js_round(x: f64) -> i64 {
    let f = x.floor();
    (if x - f >= 0.5 { f + 1.0 } else { f }) as i64
}

/// duration: `42s`, `5m03s`, `2h07m`.
pub(crate) fn duration(seconds: f64) -> String {
    use crate::shared::formats::js_json::number_text as t;
    let (h, m, s) = (
        (seconds / 3600.0).floor(),
        (seconds / 60.0).floor() % 60.0,
        seconds % 60.0,
    );
    let two = |n: f64| format!("{:0>2}", t(n));
    let truthy = |n: f64| n != 0.0 && !n.is_nan();
    if truthy(h) {
        format!("{}h{}m", t(h), two(m))
    } else if truthy(m) {
        format!("{}m{}s", t(m), two(s))
    } else {
        format!("{}s", t(s))
    }
}
