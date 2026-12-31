//! What follows `pm.expect(...)`, in Chai's words.
use super::super::cursor::Cursor;
use super::super::scope::{Scope, child};
use super::{
    Script, Subject, Unsupported, checked, compare, equals, negated, subject, validated, within,
};
use crate::api::{Check, JsonType, Relation};

/// A field, or with a second argument the field and its value.
pub(super) fn property(pointer: String, c: &mut Cursor<'_>) -> Result<Check, Unsupported> {
    checked(if c.eat(",") {
        Check::JsonEquals {
            pointer,
            equals: c.literal()?,
        }
    } else {
        Check::JsonPointer(pointer)
    })
}

pub(super) fn expected(c: &mut Cursor<'_>, scope: &Scope) -> Result<Vec<Check>, Unsupported> {
    c.need("pm.expect")?;
    c.need("(")?;
    if let Some(check) = validated(c, scope)? {
        c.need(")")?;
        c.need(".")?;
        c.need("to.be.")?;
        return c.word(&["true"]).map(|_| vec![check]).ok_or(Script);
    }
    let got = scope.got(c)?;
    let gentle = got.is_some();
    let subject = match got {
        Some(pointer) => Subject::Json(pointer),
        None => subject(c, scope)?,
    };
    c.need(")")?;
    c.need(".")?;
    if !gentle && c.eat("to.have.jsonSchema(") {
        let Subject::Json(pointer) = subject else {
            return Err(Script);
        };
        let schema = scope.schema(c)?;
        c.need(")")?;
        return Ok(vec![checked(Check::JsonSchema { pointer, schema })?]);
    }
    let before = c.eat("not.");
    c.need("to.")?;
    let not = before || c.eat("not.");
    // Nothing is not a value, and Mesa would call it missing.
    if gentle && not {
        return Err(Script);
    }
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
    // An object has no size here, so its emptiness fails instead of being guessed.
    if c.word(&["be.empty"]).is_some() {
        let Subject::Json(pointer) = subject else {
            return Err(Script);
        };
        return Ok(vec![empty(pointer, not)?]);
    }
    if !not && let Some(how) = c.word(&["be.closeTo", "be.approximately", "be.within"]) {
        let Subject::Json(pointer) = subject else {
            return Err(Script);
        };
        c.need("(")?;
        let first = f64::from(c.number()?);
        c.need(",")?;
        let second = f64::from(c.number()?);
        c.need(")")?;
        let (least, most) = match how {
            "be.within" => (first, second),
            _ => (first - second, first + second),
        };
        // Whole numbers only, as a rounded limit could pass what Postman fails.
        let limit = |relation, than| {
            checked(Check::JsonCompare {
                pointer: pointer.clone(),
                length: false,
                relation,
                than,
            })
        };
        return Ok(vec![
            limit(Relation::AtLeast, least)?,
            limit(Relation::AtMost, most)?,
        ]);
    }
    let check = claim(subject, c)?;
    if not {
        return Ok(vec![negated(check)?]);
    }
    let mut checks = vec![check];
    if let Some(chained) = c.word(&[".that.is.not.empty", ".that.is.empty"]) {
        let Check::JsonType { pointer, .. } = &checks[0] else {
            return Err(Script);
        };
        checks.push(empty(pointer.clone(), chained == ".that.is.not.empty")?);
    }
    Ok(checks)
}

fn empty(pointer: String, not: bool) -> Result<Check, Unsupported> {
    checked(Check::JsonCompare {
        pointer,
        length: true,
        relation: if not {
            Relation::Above
        } else {
            Relation::Equal
        },
        than: 0.0,
    })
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
            "match",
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
        ("include" | "includes" | "contain" | "contains", Subject::Header(name)) if !be => {
            checked(Check::HeaderContains {
                name,
                contains: c.quoted()?.into(),
            })?
        }
        ("include" | "includes" | "contain" | "contains", Subject::Json(pointer)) if !be => {
            checked(Check::JsonContains {
                pointer,
                contains: c.literal()?,
            })?
        }
        ("match", subject) if !be => {
            let (pattern, ignore_case) = c.pattern()?;
            let pattern = pattern.into();
            checked(match subject {
                Subject::Json(pointer) => Check::JsonMatches {
                    pointer,
                    pattern,
                    ignore_case,
                },
                Subject::Header(name) => Check::HeaderMatches {
                    name,
                    pattern,
                    ignore_case,
                },
                _ => return Err(Script),
            })?
        }
        _ => return Err(Script),
    };
    c.need(")")?;
    Ok(check)
}
