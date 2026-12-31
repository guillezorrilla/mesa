//! Turn one Postman assertion into one editable check. What it cannot say exactly, it refuses.
mod expect;

use super::cursor::Cursor;
use super::scope::{Scope, child};
use crate::api::Unsupported::{self, Script};
use crate::api::{Check, Relation};

enum Subject {
    Code,
    Time,
    Text,
    Header(String),
    Json(String),
    Length(String),
}

/// What Postman calls these statuses. `ok` is exactly 200.
const NAMED: [(&str, &str); 13] = [
    ("success", "2xx"),
    ("redirection", "3xx"),
    ("clientError", "4xx"),
    ("serverError", "5xx"),
    ("error", "4xx, 5xx"),
    ("info", "1xx"),
    ("ok", "200"),
    ("accepted", "202"),
    ("badRequest", "400"),
    ("unauthorized", "401"),
    ("forbidden", "403"),
    ("notFound", "404"),
    ("rateLimited", "429"),
];

fn checked(check: Check) -> Result<Check, Unsupported> {
    check.validate().map_err(|_| Script)?;
    Ok(check)
}

const PHRASES: [(&str, u16); 12] = [
    ("OK", 200),
    ("Created", 201),
    ("Accepted", 202),
    ("No Content", 204),
    ("Bad Request", 400),
    ("Unauthorized", 401),
    ("Forbidden", 403),
    ("Not Found", 404),
    ("Conflict", 409),
    ("Unprocessable Entity", 422),
    ("Too Many Requests", 429),
    ("Internal Server Error", 500),
];

fn header(name: &str, equals: &str) -> Result<Check, Unsupported> {
    checked(Check::Header {
        name: name.into(),
        equals: equals.into(),
    })
}

fn within(limit: u16, strict: bool) -> Result<Check, Unsupported> {
    // Mesa compares integer milliseconds inclusively.
    checked(Check::WithinMs(
        limit.saturating_sub(u16::from(strict)).into(),
    ))
}

fn compare(
    pointer: String,
    length: bool,
    relation: Relation,
    c: &mut Cursor<'_>,
) -> Result<Check, Unsupported> {
    checked(Check::JsonCompare {
        pointer,
        length,
        relation,
        than: c.literal()?.parse().map_err(|_| Script)?,
    })
}

fn equals(subject: Subject, c: &mut Cursor<'_>) -> Result<Check, Unsupported> {
    match subject {
        Subject::Code => checked(Check::Status(c.number()?)),
        Subject::Header(name) => match c.quoted()? {
            "" => Err(Script),
            value => header(&name, value),
        },
        Subject::Json(pointer) => checked(Check::JsonEquals {
            pointer,
            equals: c.literal()?,
        }),
        Subject::Length(pointer) => compare(pointer, true, Relation::Equal, c),
        Subject::Time | Subject::Text => Err(Script),
    }
}

fn subject(c: &mut Cursor<'_>, scope: &Scope) -> Result<Subject, Unsupported> {
    Ok(
        if c.word(&["pm.response.code", "responseCode.code"]).is_some() {
            Subject::Code
        } else if c
            .word(&["pm.response.responseTime", "responseTime"])
            .is_some()
        {
            Subject::Time
        } else if c.eat("pm.response.text()") || c.word(&["responseBody"]).is_some() {
            Subject::Text
        } else if c.eat("pm.response.headers.get(") {
            let name = c.quoted()?.to_owned();
            c.need(")")?;
            Subject::Header(name)
        } else {
            let pointer = scope.json(c)?;
            if c.eat(".length") {
                Subject::Length(pointer)
            } else {
                Subject::Json(pointer)
            }
        },
    )
}

/// `tests['name'] = subject === literal`, as older collections write it.
pub(super) fn legacy(c: &mut Cursor<'_>, scope: &Scope) -> Result<Check, Unsupported> {
    if let Some(check) = validated(c, scope)? {
        return Ok(check);
    }
    let subject = subject(c, scope)?;
    if matches!(subject, Subject::Time) {
        c.need("<")?;
        let strict = !c.eat("=");
        return within(c.number()?, strict);
    }
    c.need("===")?;
    equals(subject, c)
}

/// One comparison of an `if`, and whether it is turned around.
pub(super) fn condition(c: &mut Cursor<'_>, scope: &Scope) -> Result<(Check, bool), Unsupported> {
    let subject = subject(c, scope)?;
    // A status is always a number, so loose equality means the same.
    let code = matches!(subject, Subject::Code);
    if c.eat("===") || code && c.eat("==") {
        return Ok((equals(subject, c)?, false));
    }
    if c.eat("!==") || code && c.eat("!=") {
        return Ok((equals(subject, c)?, true));
    }
    let relation = [
        ("<=", Relation::AtMost),
        (">=", Relation::AtLeast),
        ("<", Relation::Below),
        (">", Relation::Above),
    ]
    .into_iter()
    .find_map(|(sign, relation)| c.eat(sign).then_some(relation))
    .ok_or(Script)?;
    let check = match subject {
        Subject::Json(pointer) => compare(pointer, false, relation, c)?,
        Subject::Length(pointer) => compare(pointer, true, relation, c)?,
        Subject::Code => {
            let limit = c.number()?;
            let class = limit / 100;
            let classes = match relation {
                Relation::Below if limit % 100 == 0 => 1..class.min(6),
                Relation::AtLeast if limit % 100 == 0 => class.max(1)..6,
                _ => return Err(Script),
            };
            let listed: Vec<String> = classes.map(|n| format!("{n}xx")).collect();
            checked(Check::StatusIn(listed.join(", ")))?
        }
        _ => return Err(Script),
    };
    Ok((check, false))
}

/// A comparison has no opposite here, as text is neither above nor below a number.
fn negated(check: Check) -> Result<Check, Unsupported> {
    checked(Check::Not(Box::new(check)))
}

pub(super) fn read(c: &mut Cursor<'_>, scope: &Scope) -> Result<Vec<Check>, Unsupported> {
    if c.eat("pm.response.to.not.") || c.eat("pm.response.not.to.") {
        return Ok(vec![negated(response(c, scope)?)?]);
    }
    if c.eat("pm.response.to.") {
        return Ok(vec![response(c, scope)?]);
    }
    expect::expected(c, scope)
}

/// `tv4.validate(body, schema)`.
fn validated(c: &mut Cursor<'_>, scope: &Scope) -> Result<Option<Check>, Unsupported> {
    if !scope.calls(c, "tv4", ".validate") {
        return Ok(None);
    }
    c.need("(")?;
    let pointer = scope.json(c)?;
    c.need(",")?;
    let schema = scope.schema(c)?;
    c.need(")")?;
    checked(Check::JsonSchema { pointer, schema }).map(Some)
}

fn response(c: &mut Cursor<'_>, scope: &Scope) -> Result<Check, Unsupported> {
    if c.eat("be.") {
        let name = c.name()?;
        let (_, status) = NAMED.iter().find(|(n, _)| *n == name).ok_or(Script)?;
        return checked(match status.parse() {
            Ok(code) => Check::Status(code),
            Err(_) => Check::StatusIn((*status).into()),
        });
    }
    c.need("have.")?;
    let what = c
        .word(&["status", "header", "jsonBody", "jsonSchema"])
        .ok_or(Script)?;
    c.need("(")?;
    let check = match what {
        "status" if c.0.trim_start().starts_with(['\'', '"', '`']) => {
            // A name means its code, as HTTP/2 sends no name at all.
            let name = c.quoted()?;
            let (_, code) = PHRASES.iter().find(|(p, _)| *p == name).ok_or(Script)?;
            checked(Check::Status(*code))?
        }
        "status" => checked(Check::Status(c.number()?))?,
        "header" => {
            let name = c.quoted()?;
            let value = if c.eat(",") { c.quoted()? } else { "" };
            header(name, value)?
        }
        "jsonSchema" => checked(Check::JsonSchema {
            pointer: String::new(),
            schema: scope.schema(c)?,
        })?,
        _ => {
            let path = c.quoted()?;
            if path.contains('[') {
                return Err(Script);
            }
            let mut keys = path.split('.');
            expect::property(keys.try_fold(String::new(), |at, key| child(&at, key))?, c)?
        }
    };
    c.need(")")?;
    Ok(check)
}
