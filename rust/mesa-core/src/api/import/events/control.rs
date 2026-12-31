//! Which request runs next, or not at all, always or under one comparison. Nothing else may stand in
//! such a branch, so a condition can never hide a test.
use super::{assertion, cursor::Cursor, logged, scope::Scope};
use crate::api::Unsupported::{self, Script};
use crate::api::{Jump, Skip};

fn next(c: &mut Cursor<'_>) -> Result<Option<Jump>, Unsupported> {
    if c.word(&["pm.execution.setNextRequest", "postman.setNextRequest"])
        .is_none()
    {
        return Ok(None);
    }
    c.need("(")?;
    let to = if c.word(&["null"]).is_some() {
        None
    } else {
        Some(c.quoted()?.to_owned())
    };
    c.need(")")?;
    Ok(Some(Jump {
        to,
        when: None,
        unless: false,
    }))
}

fn skip(c: &mut Cursor<'_>) -> Result<Option<Skip>, Unsupported> {
    if c.word(&["pm.execution.skipRequest"]).is_none() {
        return Ok(None);
    }
    c.need("(")?;
    c.need(")")?;
    Ok(Some(Skip::default()))
}

/// The rules in `{ ... }`, or in one statement without braces.
fn block<T>(
    c: &mut Cursor<'_>,
    scope: &Scope,
    rule: fn(&mut Cursor<'_>) -> Result<Option<T>, Unsupported>,
) -> Result<Vec<T>, Unsupported> {
    if !c.eat("{") {
        return Ok(vec![rule(c)?.ok_or(Script)?]);
    }
    let mut rules = vec![];
    loop {
        while c.eat(";") {}
        if c.eat("}") {
            return Ok(rules);
        }
        if !logged(c, scope)? {
            rules.push(rule(c)?.ok_or(Script)?);
        }
        if !c.end() {
            return Err(Script);
        }
    }
}

/// None when the script goes on with something else.
pub(super) fn jumps(c: &mut Cursor<'_>, scope: &Scope) -> Result<Option<Vec<Jump>>, Unsupported> {
    if c.word(&["if"]).is_none() {
        return Ok(next(c)?.map(|jump| vec![jump]));
    }
    c.need("(")?;
    let (check, unless) = assertion::condition(c, scope)?;
    c.need(")")?;
    let under = |rules: Vec<Jump>, unless| {
        let check = check.clone();
        rules.into_iter().map(move |jump| Jump {
            when: Some(check.clone()),
            unless,
            ..jump
        })
    };
    let mut rules: Vec<Jump> = under(block(c, scope, next)?, unless).collect();
    // Without braces, the statement before `else` ends in a semicolon.
    let before = c.0;
    while c.eat(";") {}
    if c.word(&["else"]).is_some() {
        rules.extend(under(block(c, scope, next)?, !unless));
    } else {
        c.0 = before;
    }
    Ok(Some(rules))
}

/// None when the script goes on with something else.
pub(super) fn skips(c: &mut Cursor<'_>) -> Result<Option<Vec<Skip>>, Unsupported> {
    if c.word(&["if"]).is_none() {
        return Ok(skip(c)?.map(|skip| vec![skip]));
    }
    c.need("(")?;
    let mut unless = c.eat("!");
    c.need("pm.variables.get")?;
    c.need("(")?;
    let name = c.quoted()?.to_owned();
    c.need(")")?;
    let mut equals = None;
    if !unless && !c.0.trim_start().starts_with(')') {
        unless = c.eat("!==");
        if !unless {
            c.need("===")?;
        }
        equals = Some(c.quoted()?.to_owned());
    }
    c.need(")")?;
    let rules = block(c, &Scope::default(), skip)?;
    Ok(Some(
        rules
            .into_iter()
            .map(|_| Skip {
                name: Some(name.clone()),
                equals: equals.clone(),
                unless,
            })
            .collect(),
    ))
}
