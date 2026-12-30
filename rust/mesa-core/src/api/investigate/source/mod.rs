//! Reads a test file as text: which requests it makes, and the status it asserts for each.
//! It runs nothing. What it cannot follow stays without a status, never guessed.
mod lex;
mod outline;
mod requests;
mod skipped;
mod status;
#[cfg(test)]
mod tests;
mod trace;

use outline::Source;
use std::time::Instant;

/// One request a test file makes.
#[derive(Debug, PartialEq)]
pub(super) struct Found {
    pub line: usize,
    /// The one status its test asserts.
    pub status: Option<u16>,
    /// Its test is skipped or expected to fail, so it proves nothing.
    pub skipped: bool,
}

/// The requests in `text` with `method` and a route that `same` accepts.
pub(super) fn scan(
    file: &str,
    text: &str,
    method: &str,
    same: &dyn Fn(&str) -> bool,
    deadline: Instant,
) -> Option<Vec<Found>> {
    let source = Source::read(file, text, deadline)?;
    let skipped = skipped::regions(&source);
    let found = requests::find(&source, method, same)
        .into_iter()
        .take_while(|_| !source.expired())
        .map(|request| Found {
            line: source.tokens[request.at].line,
            status: trace::status(&source, &request),
            skipped: skipped.iter().any(|region| region.contains(&request.at)),
        })
        .collect();
    (!source.expired()).then_some(found)
}
