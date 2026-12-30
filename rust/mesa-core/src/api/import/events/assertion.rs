//! Turn one Postman assertion into one editable check. What it cannot say exactly, it refuses.
use super::cursor::Cursor;
use super::scope::Scope;
use crate::api::Unsupported::{self, Script};
use crate::api::{Check, JsonType};

enum Subject {
    Code,
    Time,
    Text,
    Header(String),
    Json(String),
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
            Subject::Json(scope.json(c)?)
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

pub(super) fn read(c: &mut Cursor<'_>, scope: &Scope) -> Result<Check, Unsupported> {
    if c.eat("pm.response.to.be.") {
        let name = c.name()?;
        let (_, status) = NAMED.iter().find(|(n, _)| *n == name).ok_or(Script)?;
        return checked(match status.parse() {
            Ok(code) => Check::Status(code),
            Err(_) => Check::StatusIn((*status).into()),
        });
    }
    if c.eat("pm.response.to.have.") {
        let status = c.word(&["status", "header"]).ok_or(Script)? == "status";
        c.need("(")?;
        let check = if status {
            checked(Check::Status(c.number()?))?
        } else {
            let name = c.quoted()?;
            let value = if c.eat(",") { c.quoted()? } else { "" };
            header(name, value)?
        };
        c.need(")")?;
        return Ok(check);
    }
    c.need("pm.expect")?;
    c.need("(")?;
    let subject = subject(c, scope)?;
    c.need(")")?;
    c.need(".")?;
    c.need("to.")?;
    if c.eat("not.be.undefined") {
        let Subject::Json(pointer) = subject else {
            return Err(Script);
        };
        return checked(Check::JsonPointer(pointer));
    }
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
            "have.property",
            "include",
            "includes",
            "contain",
            "contains",
        ])
        .ok_or(Script)?;
    c.need("(")?;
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
        ("have.property", Subject::Json(pointer)) if !be => {
            let pointer = super::scope::child(&pointer, c.quoted()?)?;
            checked(if c.eat(",") {
                Check::JsonEquals {
                    pointer,
                    equals: c.literal()?,
                }
            } else {
                Check::JsonPointer(pointer)
            })?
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
