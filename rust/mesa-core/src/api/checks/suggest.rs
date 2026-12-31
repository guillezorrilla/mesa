//! Checks its contract promises or a captured response already passes, never saved or run here.
use super::{Check, JsonType, MASK, Source, evaluate, evidence::UNAVAILABLE};
use crate::api::{Response, Suggestion};
use serde_json::Value;

const LIMIT: usize = 40;
const DEPTH: usize = 4;
const LONGEST: usize = 120;

/// Leaves out what `checks` already cover, also when they fail: a failure is kept, not contradicted.
/// What `contract` promises comes first, also when this response breaks it.
pub(in crate::api) fn suggest(
    checks: &[Check],
    response: &Response,
    contract: Vec<Check>,
) -> Vec<Suggestion> {
    let mut promised: Vec<Check> = Vec::new();
    for new in &contract {
        let known = |old: &Check| covers(old, new);
        if new.validate().is_ok() && !checks.iter().any(known) && !promised.iter().any(known) {
            promised.push(new.clone());
        }
    }
    let mut found = vec![Check::Status(response.status)];
    if let Some(header) = response
        .headers
        .iter()
        .find(|h| h.key.eq_ignore_ascii_case("content-type") && !h.value.contains(MASK))
    {
        found.push(Check::Header {
            name: header.key.clone(),
            equals: header.value.clone(),
        });
    }
    if let Ok(body) = serde_json::from_str(&response.body) {
        fields(String::new(), &body, 0, &mut found);
    }
    found.retain(|new| {
        new.validate().is_ok()
            && !checks.iter().any(|old| covers(old, new))
            && !contract
                .iter()
                .any(|old| covers(old, new) || loosens(old, new))
    });
    let from_contract = promised.len();
    promised.append(&mut found);
    promised.truncate(LIMIT);
    let outcomes = evaluate(&promised, response, Source::Capture);
    promised
        .into_iter()
        .zip(outcomes)
        .enumerate()
        .map(|(i, (check, outcome))| Suggestion {
            check,
            outcome,
            from: if i < from_contract {
                "contract"
            } else {
                "response"
            },
        })
        // A masked field can neither meet nor break its contract here.
        .filter(|row| {
            row.outcome.passed || (row.from == "contract" && row.outcome.actual != UNAVAILABLE)
        })
        .collect()
}

/// A contract that promises only the field, such as a nullable one, allows other types.
fn loosens(contract: &Check, new: &Check) -> bool {
    matches!((contract, new), (Check::JsonPointer(a), Check::JsonType { pointer: b, .. }) if a == b)
}

fn covers(old: &Check, new: &Check) -> bool {
    match (old, new) {
        (Check::Status(_) | Check::StatusIn(_), Check::Status(_)) => true,
        (
            Check::Header { name: a, .. }
            | Check::HeaderContains { name: a, .. }
            | Check::HeaderMatches { name: a, .. },
            Check::Header { name: b, .. },
        ) => a.eq_ignore_ascii_case(b),
        (Check::JsonPointer(a), Check::JsonPointer(b))
        | (Check::JsonType { pointer: a, .. }, Check::JsonPointer(b))
        | (Check::JsonEquals { pointer: a, .. }, Check::JsonPointer(b))
        | (Check::JsonContains { pointer: a, .. }, Check::JsonPointer(b))
        | (Check::JsonMatches { pointer: a, .. }, Check::JsonPointer(b)) => a == b,
        (Check::JsonType { pointer: a, .. }, Check::JsonType { pointer: b, .. })
        | (Check::JsonEquals { pointer: a, .. }, Check::JsonType { pointer: b, .. })
        | (Check::JsonEquals { pointer: a, .. }, Check::JsonEquals { pointer: b, .. }) => a == b,
        (Check::JsonType { pointer: a, r#type }, Check::JsonEquals { pointer: b, equals }) => {
            a == b
                && serde_json::from_str(equals).is_ok_and(|value| JsonType::of(&value) != *r#type)
        }
        _ => false,
    }
}

// The first item stands for its list.
fn fields(pointer: String, value: &Value, depth: usize, found: &mut Vec<Check>) {
    // Some of what is found is dropped later, so look a little past the limit.
    if found.len() > LIMIT * 4 || value == MASK {
        return;
    }
    if value.is_null() {
        // A null says nothing about the type the field has when it is set.
        if !pointer.is_empty() {
            found.push(Check::JsonPointer(pointer));
        }
        return;
    }
    found.push(Check::JsonType {
        pointer: pointer.clone(),
        r#type: JsonType::of(value),
    });
    match value {
        Value::Object(map) if depth < DEPTH => {
            for (key, value) in map {
                let key = key.replace('~', "~0").replace('/', "~1");
                fields(format!("{pointer}/{key}"), value, depth + 1, found);
            }
        }
        Value::Array(items) if depth < DEPTH => {
            if let Some(first) = items.first() {
                fields(format!("{pointer}/0"), first, depth + 1, found);
            }
        }
        Value::String(_) | Value::Bool(_) | Value::Number(_) if !value.is_f64() => {
            let equals = value.to_string();
            if equals.len() <= LONGEST {
                found.push(Check::JsonEquals { pointer, equals });
            }
        }
        _ => {}
    }
}
