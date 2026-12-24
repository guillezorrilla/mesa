//! A CSV or TSV file shown as a table (`mesa files table`), which never writes it.
#![cfg(debug_assertions)]

// Only common::Live and case: the rest of the harness goes unused here.
#[allow(dead_code)]
mod common;

use common::{Live, case, message};
use serde_json::{Value, json};

/// A byte order mark, both line endings, quotes that need not be there, and no final newline.
const ODD: &[u8] =
    b"\xef\xbb\xbfberth;boat;depth\r\n\"S10\";\"Kelp; \"\"blue\"\"\";2.5\nS9;Gull;10\r\nS1;;\r\nS2;kelpie;-1";

fn home() -> (Live, std::path::PathBuf) {
    let live = Live::new();
    let file = live.home.join("code/lantern-cove/moorings.csv");
    std::fs::write(&file, ODD).unwrap();
    (live, file)
}

fn table(live: &Live, rest: &[&str]) -> Value {
    let args = [
        &["files", "table", "lantern-cove", "moorings.csv"],
        rest,
        &["--json"],
    ]
    .concat();
    let (_, said, _) = live.run(&args, "", &[]);
    serde_json::from_str(&said).unwrap()
}

/// The first cell of each row.
fn berths(said: &Value) -> Vec<&str> {
    let rows = said["data"]["rows"].as_array().unwrap();
    rows.iter()
        .map(|row| row["cells"][0].as_str().unwrap())
        .collect()
}

#[test]
fn files_table_help() {
    case("files-table-help", &["files", "table", "--help"], 0);
}

#[test]
fn rows_are_cut_sorted_and_filtered_and_the_file_stays_as_it_was_to_the_byte() {
    let (live, file) = home();
    let all = table(&live, &[]);
    let data = &all["data"];
    assert_eq!(data["delimiter"], "semicolon");
    assert_eq!(
        data["columns"],
        json!([
            {"name": "berth", "width": 5, "numeric": false},
            {"name": "boat", "width": 12, "numeric": false},
            {"name": "depth", "width": 5, "numeric": true},
        ])
    );
    assert_eq!(
        data["rows"][0],
        json!({"number": 1, "cells": ["S10", "Kelp; \"blue\"", "2.5"]})
    );
    assert_eq!(berths(&all), ["S10", "S9", "S1", "S2"]);
    // Names in the order Finder has them, numbers by size, and an empty cell last either way.
    assert_eq!(
        berths(&table(&live, &["--sort", "1"])),
        ["S1", "S2", "S9", "S10"]
    );
    assert_eq!(
        berths(&table(&live, &["--sort", "3"])),
        ["S2", "S10", "S9", "S1"]
    );
    let down = table(&live, &["--sort", "3", "--descending"]);
    assert_eq!(berths(&down), ["S9", "S10", "S2", "S1"]);
    let kelp = table(&live, &["--filter", "KELP", "--from", "2", "--rows", "1"]);
    assert_eq!(berths(&kelp), ["S2"]);
    assert_eq!(kelp["data"]["rows"][0]["number"], 4);
    assert_eq!(
        (&kelp["data"]["matched"], &kelp["data"]["total"]),
        (&json!(2), &json!(4))
    );
    let commas = table(&live, &["--delimiter", "comma"]);
    assert_eq!(commas["data"]["columns"].as_array().unwrap().len(), 1);
    assert_eq!(std::fs::read(file).unwrap(), ODD);
}

#[test]
fn a_flag_that_makes_no_sense_is_refused() {
    let (live, _) = home();
    for (flags, said) in [
        (
            ["--delimiter", "pipe"],
            "--delimiter must be comma, semicolon or tab",
        ),
        (["--sort", "4"], "--sort must be a column from 1 to 3"),
        (["--from", "0"], "--from must be a whole number from 1"),
    ] {
        assert_eq!(message(&table(&live, &flags)), said);
    }
}
