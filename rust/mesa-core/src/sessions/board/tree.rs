//! The order the CLI lists board rows in: children under their parents.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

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
