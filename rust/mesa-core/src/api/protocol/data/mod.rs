//! One SQL statement against a file on This Mac or a PostgreSQL server. Read-only unless the request
//! says otherwise, and the source itself enforces it.
mod file;
mod postgres;

use super::peer::Access;
use super::{CONFIRM_ORIGIN, Emit, Resolved, peer::Peer};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The most rows shown.
    limit: u16,
    /// Let this statement change data.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    write: bool,
}

/// What a source reads: one statement, or its tables.
struct Ask<'a> {
    sql: &'a str,
    write: bool,
    describe: bool,
    limit: usize,
    timeout: Duration,
}

/// Rows as they arrive, up to the request's limit and 4 MiB. Private columns never leave.
struct Rows {
    columns: Vec<String>,
    rows: Vec<Vec<Value>>,
    limit: usize,
    bytes: usize,
    truncated: bool,
}

impl Rows {
    fn new(columns: Vec<String>, limit: usize) -> Self {
        Self {
            columns,
            rows: vec![],
            limit,
            bytes: 0,
            truncated: false,
        }
    }

    /// False once no more fit.
    fn push(&mut self, mut row: Vec<Value>) -> bool {
        self.bytes += row.iter().map(|v| v.to_string().len()).sum::<usize>();
        if self.rows.len() == self.limit || self.bytes > 4 << 20 {
            self.truncated = true;
            return false;
        }
        for (name, value) in self.columns.iter().zip(&mut row) {
            if super::super::sensitive(name) && !value.is_null() {
                *value = json!(super::super::MASK);
            }
        }
        self.rows.push(row);
        true
    }

    fn event(self, changed: Option<u64>) -> Value {
        json!({"type":"rows","columns":self.columns,"rows":self.rows,
            "truncated":self.truncated,"changed":changed})
    }
}

/// Tables with their columns, from rows of table, column and type.
fn tables(rows: impl IntoIterator<Item = [String; 3]>) -> Value {
    let mut tables: Vec<Value> = vec![];
    for [table, column, kind] in rows {
        if tables.last().is_none_or(|t| t["name"] != table) {
            tables.push(json!({"name":table,"columns":[]}));
        }
        if let Some(columns) = tables.last_mut().and_then(|t| t["columns"].as_array_mut()) {
            columns.push(json!({"name":column,"type":kind}));
        }
    }
    json!({"type":"tables","tables":tables})
}

impl Config {
    pub(super) fn send(
        &self,
        mut request: Resolved<'_>,
        access: Access<'_>,
        private: bool,
        describe: bool,
        timeout: u64,
        emit: &mut Emit<'_>,
    ) -> Result<(), String> {
        if !(1..=500).contains(&self.limit) {
            return Err("Show between 1 and 500 rows.".into());
        }
        if !request.headers.is_empty() {
            return Err("Remove the headers from this data request.".into());
        }
        let sql = std::mem::take(&mut request.body);
        if sql.trim().is_empty() && !describe {
            return Err("Enter one SQL statement.".into());
        }
        let ask = Ask {
            sql: sql.trim(),
            write: self.write,
            describe,
            limit: self.limit.into(),
            timeout: Duration::from_millis(timeout),
        };
        let event = if request.url.scheme() == "postgres" {
            let peer = Peer::check(&mut request, access, private)?;
            postgres::ask(&request.url, &peer, &ask)?
        } else {
            if access.login.is_some() || access.ca.is_some() {
                return Err("A file has no sign-in. Choose No auth.".into());
            }
            if access.origin != Some(request.url.as_str()) {
                return Err(CONFIRM_ORIGIN.into());
            }
            file::ask(&request.url, &ask)?
        };
        emit(event)
    }
}
