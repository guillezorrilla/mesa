//! A CSV or TSV text as records: its delimiter, found when none is given, and what its columns hold.

use csv::{ReaderBuilder, StringRecord};

/// The delimiters a file may have, as a caller names them.
pub const DELIMITERS: [(&str, u8); 3] = [("comma", b','), ("semicolon", b';'), ("tab", b'\t')];
/// How many records say which delimiter a file has.
const SNIFFED: usize = 50;

pub struct Column {
    pub name: String,
    /// The characters of its longest cell.
    pub width: usize,
    /// Every cell that holds anything holds a number.
    pub numeric: bool,
}

pub struct Table {
    pub columns: Vec<Column>,
    /// Without the first record, which names the columns.
    pub rows: Vec<StringRecord>,
}

fn records(text: &str, delimiter: u8) -> impl Iterator<Item = StringRecord> {
    // Text already read as UTF-8, and rows of any length: no record fails.
    ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes())
        .into_records()
        .filter_map(Result::ok)
}

/// The delimiter that cuts the first records into the most even rows, and of two as even, into more
/// cells; a tab for a `.tsv` that one cuts at all, and a comma for a file of one column.
pub fn delimiter_of(path: &str, text: &str) -> &'static str {
    let evenness = |delimiter: u8| {
        let lengths: Vec<usize> = records(text, delimiter)
            .take(SNIFFED)
            .map(|record| record.len())
            .collect();
        let first = lengths.first().copied().unwrap_or_default();
        let even = lengths.iter().filter(|length| **length == first).count();
        (first > 1).then_some((even, first))
    };
    if path.to_lowercase().ends_with(".tsv") && evenness(b'\t').is_some() {
        return "tab";
    }
    let mut best = ("comma", None);
    for (name, byte) in DELIMITERS {
        let found = evenness(byte);
        if found > best.1 {
            best = (name, found);
        }
    }
    best.0
}

/// The number a cell holds, as written plainly: no grouping, no unit.
pub fn number(cell: &str) -> Option<f64> {
    let cell = cell.trim();
    // Rust reads "inf" and "nan" too.
    let plain = cell.ends_with(|c: char| c.is_ascii_digit() || c == '.');
    plain.then(|| cell.parse().ok()).flatten()
}

pub fn parse(text: &str, delimiter: u8) -> Table {
    let mut records = records(text, delimiter);
    let names = records.next().unwrap_or_default();
    let rows: Vec<StringRecord> = records.collect();
    let count = rows.iter().map(StringRecord::len).max().unwrap_or_default();
    let columns = (0..count.max(names.len()))
        .map(|at| {
            let name = names.get(at).unwrap_or_default().to_owned();
            let cells = || rows.iter().filter_map(|row| row.get(at));
            let mut held = cells().filter(|cell| !cell.trim().is_empty()).peekable();
            Column {
                width: cells()
                    .map(|cell| cell.chars().count())
                    .fold(name.chars().count(), usize::max),
                numeric: held.peek().is_some() && held.all(|cell| number(cell).is_some()),
                name,
            }
        })
        .collect();
    Table { columns, rows }
}

#[cfg(test)]
mod tests {
    use super::{delimiter_of, number, parse};

    #[test]
    fn finds_the_delimiter_that_cuts_even_rows() {
        for (path, text, found) in [
            ("a.csv", "berth,boat\nS1,Kelp\n", "comma"),
            ("a.csv", "berth;depth\nS1;2,5\nS2;3,1\n", "semicolon"),
            ("a.csv", "berth\tboat\nS1\tKelp, blue\n", "tab"),
            // A comma in quotes cuts nothing.
            ("a.csv", "berth;boat\n\"S1, S2\";Kelp\n", "semicolon"),
            ("a.tsv", "a,b,c\td\n1,2,3\t4\n", "tab"),
            ("a.csv", "berth\nS1\n", "comma"),
            ("a.csv", "", "comma"),
        ] {
            assert_eq!(delimiter_of(path, text), found, "{text:?}");
        }
    }

    #[test]
    fn reads_quotes_ragged_rows_and_numbers() {
        let table = parse(
            "name,depth\r\n\"Kelp \"\"II\"\"\",2.5\r\n\"two\nlines\",,extra\r\n",
            b',',
        );
        assert_eq!(&table.rows[0][0], "Kelp \"II\"");
        assert_eq!(&table.rows[1][0], "two\nlines");
        let numeric: Vec<bool> = table.columns.iter().map(|c| c.numeric).collect();
        assert_eq!(numeric, [false, true, false]);
        assert_eq!(table.columns[0].width, 9);
        assert_eq!(number("-3e2"), Some(-300.0));
        assert!(
            ["inf", "NaN", "2 m", "", "1,200"]
                .iter()
                .all(|cell| number(cell).is_none())
        );
    }
}
