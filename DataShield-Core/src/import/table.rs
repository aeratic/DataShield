//! A CSV export read into memory: a lowercased header and the rows, every
//! cell wiped when the table is dropped.

use super::{malformed, text, ImportError};
use zeroize::Zeroize;

pub(crate) struct Table {
    pub head: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Drop for Table {
    fn drop(&mut self) {
        for r in &mut self.rows {
            for c in r.iter_mut() {
                c.zeroize();
            }
        }
    }
}

/// The lowercased, trimmed column names of a header line.
pub(crate) fn split_header(line: &str) -> Vec<String> {
    let mut r = csv::ReaderBuilder::new().has_headers(false).flexible(true).from_reader(line.as_bytes());
    r.records()
        .next()
        .and_then(|x| x.ok())
        .map(|rec| rec.iter().map(|c| c.trim().to_lowercase()).collect())
        .unwrap_or_default()
}

/// Reads every record. `header`: the first record names the columns.
pub(crate) fn read(bytes: &[u8], header: bool) -> Result<Table, ImportError> {
    let t = text(bytes);
    let mut r = csv::ReaderBuilder::new().has_headers(false).flexible(true).from_reader(t.0.as_bytes());
    let mut rows = Vec::new();
    for rec in r.records() {
        let rec = rec.map_err(malformed)?;
        let row: Vec<String> = rec.iter().map(String::from).collect();
        if row.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        rows.push(row);
    }
    let head = if header && !rows.is_empty() {
        rows.remove(0).iter().map(|c| c.trim().to_lowercase()).collect()
    } else {
        Vec::new()
    };
    Ok(Table { head, rows })
}

impl Table {
    pub fn col(&self, name: &str) -> Option<usize> {
        self.head.iter().position(|h| h == name)
    }

    /// The cell of `row` in column `name` ("" when absent).
    pub fn get<'a>(&self, row: &'a [String], name: &str) -> &'a str {
        self.col(name).and_then(|i| row.get(i)).map(|s| s.as_str()).unwrap_or("")
    }
}
