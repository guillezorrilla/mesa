//! Turn one Postman assertion into one editable check. What it cannot say exactly, it refuses.
use super::cursor::Cursor;
use super::scope::{Scope, child};
use crate::api::Unsupported::{self, Script};
use crate::api::{Check, JsonType, Relation};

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
    let subject = subject(c, scope)?;
    if matches!(subject, Subject::Time) {
        c.need("<")?;
        let strict = !c.eat("=");
        return within(c.number()?, strict);
    }
    c.need("===")?;
    equals(subject, c)
}

/// A comparison has no opposite here, as text is neither above nor below a number.
fn negated(check: Check) -> Result<Check, Unsupported> {
    checked(Check::Not(Box::new(check)))
}

pub(super) fn read(c: &mut Cursor<'_>, scope: &Scope) -> Result<Vec<Check>, Unsupported> {
    if c.eat("pm.response.to.not.") || c.eat("pm.response.not.to.") {
        return Ok(vec![negated(response(c)?)?]);
    }
    if c.eat("pm.response.to.") {
        return Ok(vec![response(c)?]);
    }
    expected(c, scope)
}

fn response(c: &mut Cursor<'_>) -> Result<Check, Unsupported> {
    if c.eat("be.") {
        let name = c.name()?;
        let (_, status) = NAMED.iter().find(|(n, _)| *n == name).ok_or(Script)?;
        return checked(match status.parse() {
            Ok(code) => Check::Status(code),
            Err(_) => Check::StatusIn((*status).into()),
        });
    }
    c.need("have.")?;
    let what = c.word(&["status", "header", "jsonBody"]).ok_or(Script)?;
    c.need("(")?;
    let check = match what {
        "status" => checked(Check::Status(c.number()?))?,
        "header" => {
            let name = c.quoted()?;
            let value = if c.eat(",") { c.quoted()? } else { "" };
            header(name, value)?
        }
        _ => {
            let path = c.quoted()?;
            if path.contains('[') {
                return Err(Script);
            }
            let mut keys = path.split('.');
            property(keys.try_fold(String::new(), |at, key| child(&at, key))?, c)?
        }
    };
    c.need(")")?;
    Ok(check)
}

/// A field, or with a second argument the field and its value.
fn property(pointer: String, c: &mut Cursor<'_>) -> Result<Check, Unsupported> {
    checked(if c.eat(",") {
        Check::JsonEquals {
            pointer,
            equals: c.literal()?,
        }
    } else {
        Check::JsonPointer(pointer)
    })
}

fn expected(c: &mut Cursor<'_>, scope: &Scope) -> Result<Vec<Check>, Unsupported> {
    c.need("pm.expect")?;
    c.need("(")?;
    let subject = subject(c, scope)?;
    c.need(")")?;
    c.need(".")?;
    let before = c.eat("not.");
    c.need("to.")?;
    let not = before || c.eat("not.");
    let exists = !not && c.word(&["exist"]).is_some();
    if exists || not && c.eat("be.undefined") {
        let Subject::Json(pointer) = subject else {
            return Err(Script);
        };
        let mut checks = vec![checked(Check::JsonPointer(pointer.clone()))?];
        if exists {
            checks.push(negated(Check::JsonType {
                pointer,
                r#type: JsonType::Null,
            })?);
        }
        return Ok(checks);
    }
    let check = claim(subject, c)?;
    Ok(vec![if not { negated(check)? } else { check }])
}

/// What follows `to.`.
fn claim(subject: Subject, c: &mut Cursor<'_>) -> Result<Check, Unsupported> {
    let be = c.eat("be.");
    if be && let Some(equals) = c.word(&["true", "false", "null"]) {
        let Subject::Json(pointer) = subject else {
            return Err(Script);
        };
        return checked(Check::JsonEquals {
            pointer,
            equals: equals.into(),
        });
    }
    let _ = !be && c.eat("deep.");
    let method = c
        .word(&[
            "equal",
            "equals",
            "eql",
            "eq",
            "oneOf",
            "a",
            "an",
            "below",
            "lessThan",
            "at.most",
            "above",
            "greaterThan",
            "at.least",
            "have.lengthOf",
            "have.length",
            "have.property",
            "include",
            "includes",
            "contain",
            "contains",
        ])
        .ok_or(Script)?;
    c.need("(")?;
    let length = matches!(subject, Subject::Length(_));
    let check = match (method, subject) {
        ("equal" | "equals" | "eql" | "eq", subject) => equals(subject, c)?,
        ("oneOf", Subject::Code) if be => {
            c.need("[")?;
            let mut codes = vec![c.number()?.to_string()];
            while c.eat(",") {
                codes.push(c.number()?.to_string());
            }
            c.need("]")?;
            checked(Check::StatusIn(codes.join(", ")))?
        }
        ("a" | "an", Subject::Json(pointer)) if be => {
            let r#type = match c.quoted()? {
                "object" => JsonType::Object,
                "array" => JsonType::Array,
                "string" => JsonType::String,
                "number" => JsonType::Number,
                "boolean" => JsonType::Boolean,
                "null" => JsonType::Null,
                _ => return Err(Script),
            };
            checked(Check::JsonType { pointer, r#type })?
        }
        ("below" | "lessThan" | "at.most", Subject::Time) if be => {
            within(c.number()?, method != "at.most")?
        }
        (
            "below" | "lessThan" | "at.most" | "above" | "greaterThan" | "at.least",
            Subject::Json(ref pointer) | Subject::Length(ref pointer),
        ) if be => {
            let relation = match method {
                "below" | "lessThan" => Relation::Below,
                "at.most" => Relation::AtMost,
                "at.least" => Relation::AtLeast,
                _ => Relation::Above,
            };
            compare(pointer.clone(), length, relation, c)?
        }
        ("have.lengthOf" | "have.length", Subject::Json(pointer)) if !be => {
            compare(pointer, true, Relation::Equal, c)?
        }
        ("have.property", Subject::Json(pointer)) if !be => {
            property(child(&pointer, c.quoted()?)?, c)?
        }
        ("include" | "includes" | "contain" | "contains", Subject::Text) if !be => {
            checked(Check::BodyContains(c.quoted()?.into()))?
        }
        ("include" | "includes" | "contain" | "contains", Subject::Json(pointer)) if !be => {
            checked(Check::JsonContains {
                pointer,
                contains: c.literal()?,
            })?
        }
        _ => return Err(Script),
    };
    c.need(")")?;
    Ok(check)
}
