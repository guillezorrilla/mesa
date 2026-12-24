//! `mesa files table`: a CSV or TSV file as rows, sorted and filtered, one page at a time. It only
//! reads: the file is never written.

use std::cmp::Ordering;
use std::process::ExitCode;

use csv::StringRecord;
use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::text::collate::natural_cmp;

mod parsed;
use parsed::{DELIMITERS, Table, number};

/// The rows of a page, and the most one may ask for.
const ROWS: usize = 200;
const MOST_ROWS: usize = 1000;
/// The most characters of a cell a page gives; the source has the rest.
const CELL: usize = 1000;

pub fn table(call: &Call, checkout: &Value, path: &str) -> Result<ExitCode, Failure> {
    let read = crate::projects::files::read_whole(checkout.clone(), path)
        .ok_or_else(|| Failure::new("not_found", format!("{path} is unavailable")))?
        .map_err(|(code, message)| Failure::new(code, message))?;
    let text = read["text"].as_str().unwrap_or_default();
    let found = parsed::delimiter_of(path, text);
    let name = call.values.value("delimiter").unwrap_or(found);
    let Some((_, byte)) = DELIMITERS.iter().find(|(known, _)| *known == name) else {
        return Err(Failure::new(
            "usage",
            "--delimiter must be comma, semicolon or tab",
        ));
    };
    let table = parsed::parse(text, *byte);
    let sort = at_least_one(call, "sort")?;
    if sort.is_some_and(|column| column > table.columns.len()) {
        return Err(Failure::new(
            "usage",
            format!("--sort must be a column from 1 to {}", table.columns.len()),
        ));
    }
    let from = at_least_one(call, "from")?.unwrap_or(1);
    let count = at_least_one(call, "rows")?.unwrap_or(ROWS).min(MOST_ROWS);
    let filter = call.values.value("filter").unwrap_or_default();
    let order = ordered(
        &table,
        filter,
        sort.map(|column| (column - 1, call.values.given("descending"))),
    );
    let page: Vec<Value> = order
        .iter()
        .skip(from - 1)
        .take(count)
        .map(|at| json!({"number": at + 1, "cells": cells(&table.rows[*at])}))
        .collect();
    let columns: Vec<Value> = table
        .columns
        .iter()
        .map(|c| json!({"name": c.name, "width": c.width, "numeric": c.numeric}))
        .collect();
    let data = json!({
        "checkout": checkout, "path": path, "delimiter": name, "columns": columns,
        "total": table.rows.len(), "matched": order.len(), "from": from, "rows": page,
    });
    Ok(say_data(call.json, &data, &said(&data)))
}

/// A flag that counts from 1.
fn at_least_one(call: &Call, flag: &str) -> Result<Option<usize>, Failure> {
    let Some(value) = call.values.value(flag) else {
        return Ok(None);
    };
    match value.parse() {
        Ok(number) if number >= 1 => Ok(Some(number)),
        _ => Err(Failure::new(
            "usage",
            format!("--{flag} must be a whole number from 1"),
        )),
    }
}

/// The places of the rows with `filter` in a cell, in the order of a column: numbers by size, text
/// as names are listed, and the empty ones last either way.
fn ordered(table: &Table, filter: &str, sort: Option<(usize, bool)>) -> Vec<usize> {
    let sought = filter.to_lowercase();
    let holds = |row: &StringRecord| {
        sought.is_empty() || row.iter().any(|cell| cell.to_lowercase().contains(&sought))
    };
    let mut order: Vec<usize> = (0..table.rows.len())
        .filter(|at| holds(&table.rows[*at]))
        .collect();
    let Some((column, descending)) = sort else {
        return order;
    };
    let numeric = table.columns[column].numeric;
    let cell = |at: &usize| table.rows[*at].get(column).unwrap_or_default().trim();
    order.sort_by(|a, b| {
        let (a, b) = (cell(a), cell(b));
        if a.is_empty() || b.is_empty() {
            return a.is_empty().cmp(&b.is_empty());
        }
        let way = match numeric {
            true => number(a).partial_cmp(&number(b)).unwrap_or(Ordering::Equal),
            false => natural_cmp(a, b),
        };
        if descending { way.reverse() } else { way }
    });
    order
}

fn cells(row: &StringRecord) -> Vec<String> {
    let clipped = |cell: &str| match cell.char_indices().nth(CELL) {
        Some((end, _)) => format!("{}...", &cell[..end]),
        None => cell.to_owned(),
    };
    row.iter().map(clipped).collect()
}

/// The page as lines, its cells with tabs between, and how much of the file it is.
fn said(data: &Value) -> String {
    let line = |cells: Vec<&str>| cells.join("\t").replace(['\r', '\n'], " ");
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let names = list(&data["columns"]);
    let rows = list(&data["rows"]);
    let mut lines = vec![line(
        names.iter().filter_map(|c| c["name"].as_str()).collect(),
    )];
    lines.extend(rows.iter().map(|row| {
        let cells = row["cells"].as_array().into_iter().flatten();
        line(cells.filter_map(Value::as_str).collect())
    }));
    lines.push(format!(
        "{} of {} rows, {} in the file",
        rows.len(),
        data["matched"],
        data["total"]
    ));
    lines.join("\n")
}
