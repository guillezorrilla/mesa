//! A Logging filter in Cloud Monitoring's terms (logs/monitoring-filter.ts `monitoringFilter`), for
//! the log_entry_count metric: its severity, resource type and labels compared with =, !=, a regex
//! or has, joined by AND, OR, NOT and parentheses; any other term is named as unmapped. A filter can
//! take several (`apart`), whose counts add up.

use crate::logs::cloud::counts::apart::{self, Node, Restriction, negated};
use crate::logs::cloud::query::{SEVERITIES, severity_rank};

/// What a filter is in Monitoring's terms: filters no entry matches two of, or the first term that
/// has none.
pub enum Mapped {
    Filters(Vec<String>),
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

fn is(field: &str, values: Vec<String>, negated: bool) -> Node {
    Node::Is(Restriction {
        field: field.to_owned(),
        values,
        negated,
    })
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
        // Not Logging's own: `noise::own_services_counted` writes it.
        || field == "metric.labels.log"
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

    fn comparison(&mut self) -> Result<Node, Stop> {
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
            return Ok(is("metric.labels.severity", all, false));
        }
        if !resource_field(&field) {
            return Self::fail(&field);
        }
        let picked = self.values()?;
        let not = op.starts_with('!');
        if op == "=~" || op == "!~" {
            if picked.len() != 1 {
                return Self::fail(&field);
            }
            let pattern = format!(".*(?:{}).*", unquote(&picked[0])?);
            let full = format!("monitoring.regex.full_match({})", json_string(&pattern));
            return Ok(is(&field, vec![full], not));
        }
        if op == ":" {
            let has = picked.iter().map(|v| format!("has_substring({v})"));
            return Ok(is(&field, has.collect(), false));
        }
        if op != "=" && op != "!=" {
            return Self::fail(&field);
        }
        Ok(is(&field, picked, not))
    }

    fn term(&mut self) -> Result<Node, Stop> {
        if matches!(self.peek(), Some("NOT" | "-")) {
            self.take();
            return Ok(negated(self.term()?));
        }
        if self.peek() == Some("(") {
            self.take();
            let inner = self.expression()?;
            if self.take().as_deref() != Some(")") {
                return Self::fail("the filter");
            }
            return Ok(inner);
        }
        self.comparison()
    }

    /// Terms joined by OR, which Logging joins before AND.
    fn any(&mut self) -> Result<Node, Stop> {
        let mut any = vec![self.term()?];
        while self.peek() == Some("OR") {
            self.take();
            any.push(self.term()?);
        }
        Ok(match any.len() {
            1 => any.remove(0),
            _ => Node::Any(any),
        })
    }

    fn expression(&mut self) -> Result<Node, Stop> {
        let mut all = vec![self.any()?];
        while self.at < self.tokens.len() && self.peek() != Some(")") {
            if self.peek() == Some("AND") {
                self.take();
            }
            all.push(self.any()?);
        }
        Ok(match all.len() {
            1 => all.remove(0),
            _ => Node::All(all),
        })
    }
}

/// `monitoringFilter`: `filter` on log_entry_count, or its first unmapped term; `None` where
/// JSON.parse of a quoted value would throw.
pub fn monitoring_filter(filter: &str) -> Option<Mapped> {
    let tokens = tokens(filter);
    let count = tokens.len();
    let mut parser = Parser { tokens, at: 0 };
    let out = match count {
        0 => return Some(Mapped::Filters(vec![String::new()])),
        _ => parser.expression(),
    };
    if out.is_ok() && parser.at != count {
        return Some(Mapped::Unmapped("the filter".into()));
    }
    match out.and_then(|node| apart::filters(node).map_err(Stop::Unmapped)) {
        Ok(filters) => Some(Mapped::Filters(filters)),
        Err(Stop::Unmapped(term)) => Some(Mapped::Unmapped(term)),
        Err(Stop::Unsure) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapped(f: &str) -> String {
        match monitoring_filter(f).unwrap() {
            Mapped::Filters(f) => f.join(" + "),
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
            mapped("resource.type=(a OR b) AND NOT (resource.labels.x:y OR resource.labels.z=w)"),
            "resource.type = one_of(\"a\", \"b\") AND NOT resource.labels.x = has_substring(\"y\") AND NOT resource.labels.z = \"w\""
        );
        assert_eq!(mapped("NOT resource.type=a"), "unmapped NOT resource.type");
        assert_eq!(mapped("jsonPayload.a=1"), "unmapped jsonPayload.a");
        assert_eq!(mapped("\"hi\""), "unmapped the text \"hi\"");
        assert_eq!(
            mapped("resource.labels.s=~\"-beta$\""),
            "resource.labels.s = monitoring.regex.full_match(\".*(?:-beta$).*\")"
        );
        assert_eq!(mapped(""), "");
    }

    #[test]
    fn what_monitoring_cannot_join_is_counted_apart() {
        let cluster = "resource.labels.cluster = \"beta\"";
        assert_eq!(
            mapped("(resource.type=run AND resource.labels.s=b) OR resource.labels.cluster=beta"),
            format!(
                "{cluster} + resource.type = \"run\" AND resource.labels.s = \"b\" AND NOT {cluster}"
            )
        );
        assert_eq!(
            mapped(
                "(resource.type=run AND resource.labels.s=b) OR (resource.type=gke AND resource.labels.n=b)"
            ),
            "resource.type = \"run\" AND resource.labels.s = \"b\" + resource.type = \"gke\" AND resource.labels.n = \"b\""
        );
        // Cloud Run has no cluster or namespace.
        assert_eq!(
            mapped(
                "((resource.type=cloud_run_revision resource.labels.service_name=b) OR resource.labels.cluster_name=beta) NOT resource.labels.namespace_name=system"
            ),
            "resource.labels.cluster_name = \"beta\" AND NOT resource.labels.namespace_name = \"system\" + resource.type = \"cloud_run_revision\" AND resource.labels.service_name = \"b\""
        );
        // What has a cluster is no Cloud Run service.
        let service =
            "(resource.labels.container_name=harbor OR resource.labels.service_name=harbor)";
        assert_eq!(
            mapped(&format!("resource.labels.cluster_name=beta {service}")),
            "resource.labels.cluster_name = \"beta\" AND resource.labels.container_name = \"harbor\""
        );
        assert_eq!(
            mapped("resource.labels.cluster_name=beta resource.labels.service_name=harbor"),
            ""
        );
        // OR joins before AND.
        assert_eq!(
            mapped("resource.labels.a=1 OR resource.labels.b=2 severity=ERROR"),
            "(resource.labels.a = \"1\" OR resource.labels.b = \"2\") AND metric.labels.severity = \"ERROR\""
        );
        assert_eq!(
            mapped("resource.type=run OR resource.labels.a=1"),
            "unmapped a resource type beside other terms"
        );
    }
}
