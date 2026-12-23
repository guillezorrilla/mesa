//! A Logging filter in Cloud Monitoring's terms (logs/monitoring-filter.ts `monitoringFilter`), for
//! the log_entry_count metric: its severity, resource type and labels compared with =, !=, a regex
//! or has, joined by AND, OR, NOT and parentheses; any other term is named as unmapped.

use crate::logs::cloud::query::{SEVERITIES, severity_rank};

/// What a filter is in Monitoring's terms: its filter, or the first term that has none.
pub enum Mapped {
    Filter(String),
    Unmapped(String),
}

/// Whether `c` is JS's `\s`.
fn space(c: char) -> bool {
    crate::shared::formats::schema::is_js_space(c)
}

/// `filter.match(TOKENS)`: `/\(|\)|"(?:[^"\\]|\\.)*"|>=|<=|!=|=~|[=<>:]|[^\s()"=<>:!~]+/g`.
fn tokens(filter: &str) -> Vec<String> {
    let s: Vec<char> = filter.chars().collect();
    let line_end = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    let word = |c: char| !space(c) && !"()\"=<>:!~".contains(c);
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let two: String = s[i..(i + 2).min(s.len())].iter().collect();
        let end = if c == '(' || c == ')' {
            Some(i + 1)
        } else if c == '"' {
            let mut j = i + 1;
            loop {
                match s.get(j) {
                    None => break None,
                    Some('"') => break Some(j + 1),
                    Some('\\') => match s.get(j + 1) {
                        Some(n) if !line_end(*n) => j += 2,
                        _ => break None,
                    },
                    Some(_) => j += 1,
                }
            }
        } else if [">=", "<=", "!=", "=~"].contains(&two.as_str()) {
            Some(i + 2)
        } else if "=<>:".contains(c) {
            Some(i + 1)
        } else if word(c) {
            Some(i + s[i..].iter().take_while(|c| word(**c)).count())
        } else {
            None
        };
        match end {
            Some(end) => {
                out.push(s[i..end].iter().collect());
                i = end;
            }
            None => i += 1,
        }
    }
    out
}

/// Why parsing stopped: a term with no Monitoring meaning, or JSON.parse throwing (V8's words).
enum Stop {
    Unmapped(String),
    Unsure,
}

struct Parser {
    tokens: Vec<String>,
    at: usize,
}

const OPS: [&str; 9] = ["=", "!=", "=~", "!~", ":", ">=", "<=", ">", "<"];

fn json_string(text: &str) -> String {
    crate::shared::formats::js_json::compact(&serde_json::json!(text))
}

/// `JSON.parse(raw) as string` of a quoted token; `Unsure` where it throws or is no string.
fn unquote(raw: &str) -> Result<String, Stop> {
    match crate::shared::formats::js_json::parse(raw) {
        Some(Some(serde_json::Value::String(s))) => Ok(s),
        _ => Err(Stop::Unsure),
    }
}

fn one_of(values: &[String]) -> String {
    if values.len() == 1 {
        values[0].clone()
    } else {
        format!("one_of({})", values.join(", "))
    }
}

/// `severitiesFor`: the severities at or past `severity` in `op`'s direction.
fn severities_for(op: &str, severity: &str) -> Option<Vec<&'static str>> {
    let rank = severity_rank(severity);
    if rank >= SEVERITIES.len() {
        return None;
    }
    let pick: fn(usize, usize) -> bool = match op {
        "=" => |r, rank| r == rank,
        ">=" => |r, rank| r <= rank,
        ">" => |r, rank| r < rank,
        "<=" => |r, rank| r >= rank,
        "<" => |r, rank| r > rank,
        _ => return None,
    };
    Some(
        SEVERITIES
            .iter()
            .enumerate()
            .filter(|(at, _)| pick(*at, rank))
            .map(|(_, s)| *s)
            .collect(),
    )
}

/// `/^resource\.(type|labels\.[\w-]+)$/`.
fn resource_field(field: &str) -> bool {
    field == "resource.type"
        || field.strip_prefix("resource.labels.").is_some_and(|l| {
            !l.is_empty()
                && l.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })
}

impl Parser {
    fn peek(&self) -> Option<&str> {
        self.tokens.get(self.at).map(String::as_str)
    }

    fn take(&mut self) -> Option<String> {
        let t = self.tokens.get(self.at).cloned();
        self.at += 1;
        t
    }

    fn fail<T>(term: &str) -> Result<T, Stop> {
        Err(Stop::Unmapped(term.to_owned()))
    }

    fn values(&mut self) -> Result<Vec<String>, Stop> {
        if self.peek() == Some("(") {
            self.take();
            let mut all = self.values()?;
            while self.peek() == Some("OR") {
                self.take();
                all.extend(self.values()?);
            }
            if self.take().as_deref() != Some(")") {
                return Self::fail("the filter");
            }
            return Ok(all);
        }
        let Some(raw) = self.take() else {
            return Self::fail("the filter");
        };
        if raw == "(" || raw == ")" {
            return Self::fail("the filter");
        }
        Ok(vec![if raw.starts_with('"') {
            raw
        } else {
            json_string(&raw)
        }])
    }

    fn comparison(&mut self) -> Result<String, Stop> {
        let Some(field) = self.take() else {
            return Self::fail("the filter");
        };
        if !self.peek().is_some_and(|p| OPS.contains(&p)) {
            let term = if field.starts_with('"') {
                format!("the text {field}")
            } else {
                field
            };
            return Self::fail(&term);
        }
        let op = self.take().unwrap_or_default();
        if field == "severity" {
            let mut sets = Vec::new();
            for v in self.values()? {
                sets.push(severities_for(&op, &unquote(&v)?.to_uppercase()));
            }
            let Some(sets) = sets.into_iter().collect::<Option<Vec<_>>>() else {
                return Self::fail("the filter");
            };
            let mut all: Vec<&str> = Vec::new();
            for s in sets.into_iter().flatten() {
                if !all.contains(&s) {
                    all.push(s);
                }
            }
            let all: Vec<String> = all.iter().map(|s| json_string(s)).collect();
            return Ok(format!("metric.labels.severity = {}", one_of(&all)));
        }
        if !resource_field(&field) {
            return Self::fail(&field);
        }
        let picked = self.values()?;
        let negate = if op.starts_with('!') { "NOT " } else { "" };
        if op == "=~" || op == "!~" {
            if picked.len() != 1 {
                return Self::fail(&field);
            }
            let pattern = format!(".*(?:{}).*", unquote(&picked[0])?);
            let full = format!("monitoring.regex.full_match({})", json_string(&pattern));
            return Ok(format!("{negate}{field} = {full}"));
        }
        if op == ":" {
            let has: Vec<String> = picked
                .iter()
                .map(|v| format!("has_substring({v})"))
                .collect();
            return Ok(format!("{field} = {}", one_of(&has)));
        }
        if op != "=" && op != "!=" {
            return Self::fail(&field);
        }
        Ok(format!("{negate}{field} = {}", one_of(&picked)))
    }

    fn term(&mut self) -> Result<String, Stop> {
        if matches!(self.peek(), Some("NOT" | "-")) {
            self.take();
            return Ok(format!("NOT {}", self.term()?));
        }
        if self.peek() == Some("(") {
            self.take();
            let inner = self.expression()?;
            if self.take().as_deref() != Some(")") {
                return Self::fail("the filter");
            }
            return Ok(format!("({inner})"));
        }
        self.comparison()
    }

    fn expression(&mut self) -> Result<String, Stop> {
        let mut out = self.term()?;
        while self.at < self.tokens.len() && self.peek() != Some(")") {
            let op = if self.peek() == Some("OR") {
                "OR"
            } else {
                "AND"
            };
            if matches!(self.peek(), Some("AND" | "OR")) {
                self.take();
            }
            out = format!("{out} {op} {}", self.term()?);
        }
        Ok(out)
    }
}

/// `monitoringFilter`: `filter` on log_entry_count, or its first unmapped term; `None` where
/// JSON.parse of a quoted value would throw.
pub fn monitoring_filter(filter: &str) -> Option<Mapped> {
    let tokens = tokens(filter);
    let count = tokens.len();
    let mut parser = Parser { tokens, at: 0 };
    let out = if count == 0 {
        Ok(String::new())
    } else {
        parser.expression()
    };
    match out {
        Ok(_) if parser.at != count => Some(Mapped::Unmapped("the filter".into())),
        Ok(out) => Some(Mapped::Filter(out)),
        Err(Stop::Unmapped(term)) => Some(Mapped::Unmapped(term)),
        Err(Stop::Unsure) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapped(f: &str) -> String {
        match monitoring_filter(f).unwrap() {
            Mapped::Filter(f) => f,
            Mapped::Unmapped(t) => format!("unmapped {t}"),
        }
    }

    #[test]
    fn maps_labels_and_severity() {
        assert_eq!(
            mapped("resource.labels.cluster_name=\"beta\" severity>=error"),
            "resource.labels.cluster_name = \"beta\" AND metric.labels.severity = one_of(\"EMERGENCY\", \"ALERT\", \"CRITICAL\", \"ERROR\")"
        );
        assert_eq!(
            mapped("NOT (resource.type=(a OR b) OR resource.labels.x:y)"),
            "NOT (resource.type = one_of(\"a\", \"b\") OR resource.labels.x = has_substring(\"y\"))"
        );
        assert_eq!(mapped("jsonPayload.a=1"), "unmapped jsonPayload.a");
        assert_eq!(mapped("\"hi\""), "unmapped the text \"hi\"");
        assert_eq!(
            mapped("resource.labels.s=~\"-beta$\""),
            "resource.labels.s = monitoring.regex.full_match(\".*(?:-beta$).*\")"
        );
        assert_eq!(mapped(""), "");
    }
}
