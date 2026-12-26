//! `columns` in packages/cli/src/output/columns.ts: rows as aligned columns, every column but the
//! last padded to its widest cell (in UTF-16 units, as `length` counts), the line's end trimmed.

pub fn columns(rows: &[Vec<&str>]) -> Vec<String> {
    let width = |s: &str| s.encode_utf16().count();
    let mut widths: Vec<usize> = Vec::new();
    for row in rows {
        for (i, cell) in row.iter().enumerate() {
            match widths.get_mut(i) {
                Some(w) => *w = (*w).max(width(cell)),
                None => widths.push(width(cell)),
            }
        }
    }
    rows.iter()
        .map(|row| {
            let cells: Vec<String> = row
                .iter()
                .enumerate()
                .map(|(i, cell)| {
                    let pad = if i + 1 < row.len() {
                        widths[i].saturating_sub(width(cell))
                    } else {
                        0
                    };
                    format!("{cell}{}", " ".repeat(pad))
                })
                .collect();
            // trimEnd's whitespace: Rust's, less NEL, plus the BOM.
            cells
                .join("  ")
                .trim_end_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
                .to_owned()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::columns;

    #[test]
    fn pads_all_but_the_last_column() {
        let rows = vec![vec!["Docs", "a"], vec!["Releases", "b"]];
        assert_eq!(columns(&rows), ["Docs      a", "Releases  b"]);
        assert_eq!(columns(&[vec!["x", ""]]), ["x"]);
    }
}
