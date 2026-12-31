//! A SQLite file, or a CSV file as the table `data` of a database in memory.
use super::{Ask, Rows, tables};
use rusqlite::limits::Limit;
use rusqlite::{Connection, OpenFlags, params_from_iter, types::ValueRef};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::mpsc;
use url::Url;

const OPEN: &str = "Cannot open this file. Use the absolute path of a file on this Mac.";
const CSV_LIMIT: u64 = 32 << 20;

fn path(url: &Url) -> Result<PathBuf, String> {
    let encoded: Vec<u8> = url.path().bytes().collect();
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut at = 0;
    while at < encoded.len() {
        let pair = encoded.get(at + 1..at + 3).filter(|_| encoded[at] == b'%');
        let byte = pair
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        at += if byte.is_some() { 3 } else { 1 };
        bytes.push(byte.unwrap_or_else(|| encoded[at - 1]));
    }
    let path = PathBuf::from(String::from_utf8(bytes).map_err(|_| OPEN)?);
    if url.query().is_some() || !path.is_absolute() || !path.is_file() {
        return Err(OPEN.into());
    }
    Ok(path)
}

fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn csv(path: &PathBuf) -> Result<Connection, String> {
    const INVALID: &str = "Use a UTF-8 CSV file with distinct column names, up to 32 MiB.";
    if std::fs::metadata(path).map_err(|_| OPEN)?.len() > CSV_LIMIT {
        return Err(INVALID.into());
    }
    let mut reader = csv::Reader::from_path(path).map_err(|_| INVALID)?;
    let names: Vec<String> = reader
        .headers()
        .map_err(|_| INVALID)?
        .iter()
        .map(quoted)
        .collect();
    if names.is_empty() || names.len() > 128 {
        return Err(INVALID.into());
    }
    let memory = Connection::open_in_memory().map_err(|_| INVALID)?;
    let columns: Vec<String> = names.iter().map(|name| format!("{name} TEXT")).collect();
    let create = format!("CREATE TABLE data ({})", columns.join(", "));
    memory.execute(&create, []).map_err(|_| INVALID)?;
    let marks = vec!["?"; names.len()].join(", ");
    memory.execute_batch("BEGIN").map_err(|_| INVALID)?;
    {
        let insert = format!("INSERT INTO data VALUES ({marks})");
        let mut insert = memory.prepare(&insert).map_err(|_| INVALID)?;
        for row in reader.records() {
            let row = row.map_err(|_| INVALID)?;
            insert
                .execute(params_from_iter(row.iter()))
                .map_err(|_| INVALID)?;
        }
    }
    memory
        .execute_batch("COMMIT; PRAGMA query_only = ON")
        .map_err(|_| INVALID)?;
    Ok(memory)
}

fn cell(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        // The app's own number type would round a larger one.
        ValueRef::Integer(n) if n.unsigned_abs() > (1 << 53) - 1 => json!(n.to_string()),
        ValueRef::Integer(n) => json!(n),
        ValueRef::Real(n) => json!(n),
        ValueRef::Text(text) => json!(String::from_utf8_lossy(text)),
        ValueRef::Blob(bytes) => json!(format!("[{} bytes]", bytes.len())),
    }
}

pub(super) fn ask(url: &Url, ask: &Ask<'_>) -> Result<Value, String> {
    let path = path(url)?;
    let csv_file = url.scheme() == "csv";
    if ask.write && csv_file {
        return Err("A CSV file is read-only here.".into());
    }
    let db = if csv_file {
        csv(&path)?
    } else {
        let mode = if ask.write {
            OpenFlags::SQLITE_OPEN_READ_WRITE
        } else {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        };
        Connection::open_with_flags(&path, mode | OpenFlags::SQLITE_OPEN_NO_MUTEX)
            .map_err(|_| OPEN)?
    };
    // One confirmed file. A statement cannot reach another.
    db.set_limit(Limit::SQLITE_LIMIT_ATTACHED, 0)
        .map_err(|_| OPEN)?;
    db.busy_timeout(ask.timeout).map_err(|_| OPEN)?;
    let stop = db.get_interrupt_handle();
    let (done, waiting) = mpsc::channel::<()>();
    let limit = ask.timeout;
    std::thread::spawn(move || {
        if waiting.recv_timeout(limit) == Err(mpsc::RecvTimeoutError::Timeout) {
            stop.interrupt();
        }
    });
    let result = read(&db, ask).map_err(|e| match e.sqlite_error_code() {
        Some(rusqlite::ErrorCode::ReadOnly) => {
            "This request is read-only. Nothing was changed.".into()
        }
        Some(rusqlite::ErrorCode::OperationInterrupted) => "Request timed out.".into(),
        Some(rusqlite::ErrorCode::NotADatabase) => "This file is not a SQLite database.".into(),
        _ if matches!(e, rusqlite::Error::MultipleStatement) => "Enter one SQL statement.".into(),
        _ => format!("SQLite: {e}"),
    });
    drop(done);
    result
}

fn read(db: &Connection, ask: &Ask<'_>) -> rusqlite::Result<Value> {
    if ask.describe {
        let mut list = db.prepare(
            "SELECT m.name, c.name, c.type FROM sqlite_schema m, pragma_table_info(m.name) c \
             WHERE m.type IN ('table', 'view') AND m.name NOT LIKE 'sqlite_%' ORDER BY m.name, c.cid",
        )?;
        let rows = list
            .query_map([], |row| Ok([row.get(0)?, row.get(1)?, row.get(2)?]))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        return Ok(tables(rows));
    }
    let mut statement = db.prepare(ask.sql)?;
    let columns = statement.column_names().map(str::to_owned);
    let mut rows = Rows::new(columns.collect(), ask.limit);
    let width = rows.columns.len();
    let before = db.total_changes();
    let mut found = statement.query([])?;
    while let Some(row) = found.next()? {
        let cells = (0..width).map(|i| row.get_ref(i).map(cell));
        // A statement that changes data has to run to its end.
        if !rows.push(cells.collect::<rusqlite::Result<_>>()?) && !ask.write {
            break;
        }
    }
    drop(found);
    let changed = db.total_changes() - before;
    Ok(rows.event((ask.write && (width == 0 || changed > 0)).then_some(changed)))
}
