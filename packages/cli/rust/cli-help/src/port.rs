//! The Rust port of `src/help/usage.ts`: help for a person at a terminal, from the command
//! table as data. Values keep JS's semantics where the recorded inputs reach them: `String()`
//! of any value, widths in UTF-16 code units, and a `TypeError` wherever JS would throw one.

#![forbid(unsafe_code)]

use serde_json::Value;

fn type_error(what: &str) -> String {
    format!("TypeError: {what}")
}

/// `value.key`: an own property of an object, undefined (`None`) on any other value;
/// a `TypeError` on null and undefined.
fn get<'a>(value: Option<&'a Value>, key: &str) -> Result<Option<&'a Value>, String> {
    match value {
        None | Some(Value::Null) => Err(type_error(&format!(
            "Cannot read properties of {} (reading '{key}')",
            if value.is_none() { "undefined" } else { "null" }
        ))),
        Some(Value::Object(map)) => Ok(map.get(key)),
        Some(_) => Ok(None),
    }
}

/// `a ?? b` for a property: none when undefined or null.
fn present(value: Option<&Value>) -> Option<&Value> {
    value.filter(|v| !v.is_null())
}

/// JS truthiness.
fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// `Number.prototype.toString()`: the shortest round trip, in exponent form outside 1e-7..1e21.
fn number_string(n: &serde_json::Number) -> String {
    if let Some(i) = n.as_i64() {
        return i.to_string();
    }
    if let Some(u) = n.as_u64() {
        return u.to_string();
    }
    let f = n.as_f64().unwrap_or(0.0);
    if f == 0.0 {
        return "0".into();
    }
    let sign = if f < 0.0 { "-" } else { "" };
    let sci = format!("{:e}", f.abs());
    let Some((mantissa, exp)) = sci.split_once('e') else {
        return f.to_string();
    };
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    let n = exp.parse::<i32>().unwrap_or(0) + 1;
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let e = n - 1;
        let e = if e >= 0 {
            format!("+{e}")
        } else {
            e.to_string()
        };
        if k == 1 {
            format!("{digits}e{e}")
        } else {
            format!("{}.{}e{e}", &digits[..1], &digits[1..])
        }
    };
    format!("{sign}{body}")
}

/// `String(value)`, and what a template literal prints.
fn js_string(value: Option<&Value>) -> String {
    match value {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => number_string(n),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(items)) => join_values(items.iter().map(Some), ","),
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

/// `Array.prototype.join`: null and undefined print as nothing.
fn join_values<'a>(items: impl Iterator<Item = Option<&'a Value>>, sep: &str) -> String {
    items
        .map(|v| match v {
            None | Some(Value::Null) => String::new(),
            v => js_string(v),
        })
        .collect::<Vec<_>>()
        .join(sep)
}

/// `Object.entries(value)`: an object's own keys, a string's code units, an array's items;
/// a `TypeError` on null and undefined.
fn entries(value: Option<&Value>) -> Result<Vec<(String, Option<Value>)>, String> {
    match value {
        None | Some(Value::Null) => Err(type_error("Cannot convert undefined or null to object")),
        Some(Value::Object(map)) => Ok(map
            .iter()
            .map(|(k, v)| (k.clone(), Some(v.clone())))
            .collect()),
        Some(Value::Array(items)) => Ok(items
            .iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), Some(v.clone())))
            .collect()),
        // A code unit, never read past its index: only `.type` and `.description` are, both undefined.
        Some(Value::String(s)) => Ok((0..s.encode_utf16().count())
            .map(|i| (i.to_string(), Some(Value::Bool(true))))
            .collect()),
        Some(_) => Ok(Vec::new()),
    }
}

/// `value.map` or `value.filter`: only an array has them.
fn array<'a>(value: Option<&'a Value>, method: &str) -> Result<&'a Vec<Value>, String> {
    match value {
        Some(Value::Array(items)) => Ok(items),
        None | Some(Value::Null) => Err(type_error(&format!(
            "Cannot read properties of {} (reading '{method}')",
            if value.is_none() { "undefined" } else { "null" }
        ))),
        Some(_) => Err(type_error(&format!("value.{method} is not a function"))),
    }
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// JS `trimEnd`: WhiteSpace and LineTerminator.
fn trim_end(s: &str) -> &str {
    s.trim_end_matches(|c: char| {
        matches!(
            c,
            '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200a}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{202f}'
                    | '\u{205f}'
                    | '\u{3000}'
                    | '\u{feff}'
        )
    })
}

/// `columns(rows, '  ')` from `src/output/columns.ts`: every column but the last padded to its
/// widest cell, in UTF-16 code units.
fn columns(rows: &[Vec<String>]) -> Vec<String> {
    let mut widths: Vec<usize> = Vec::new();
    for row in rows {
        for (i, cell) in row.iter().enumerate() {
            let len = utf16_len(cell);
            match widths.get_mut(i) {
                Some(w) => *w = (*w).max(len),
                None => widths.push(len),
            }
        }
    }
    rows.iter()
        .map(|row| {
            let cells: Vec<String> = row
                .iter()
                .enumerate()
                .map(|(i, cell)| {
                    if i < row.len() - 1 {
                        let pad = widths[i].saturating_sub(utf16_len(cell));
                        format!("{cell}{}", " ".repeat(pad))
                    } else {
                        cell.clone()
                    }
                })
                .collect();
            format!("  {}", trim_end(&cells.join("  ")))
        })
        .collect()
}

/// A cell: `String(c)`, empty for null and undefined.
fn cell(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        v => js_string(v),
    }
}

fn flag_word_of(name: &str, r#type: Option<&Value>) -> String {
    let string = matches!(r#type, Some(Value::String(t)) if t == "string");
    format!("--{name}{}", if string { " <string>" } else { "" })
}

fn flag_rows(flags: Option<&Value>) -> Result<Vec<String>, String> {
    let rows = entries(flags)?
        .into_iter()
        .map(|(name, f)| {
            Ok(vec![
                flag_word_of(&name, get(f.as_ref(), "type")?),
                cell(get(f.as_ref(), "description")?),
            ])
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(columns(&rows))
}

/// `parseArgSpec` from `src/command.ts`, as the word help prints.
fn arg_word(spec: &Value) -> Result<String, String> {
    let Value::String(spec) = spec else {
        return Err(match spec {
            Value::Null => type_error("Cannot read properties of null (reading 'endsWith')"),
            _ => type_error("spec.endsWith is not a function"),
        });
    };
    Ok(if let Some(name) = spec.strip_suffix("...") {
        format!("[{name}...]")
    } else if let Some(name) = spec.strip_suffix('?') {
        format!("[{name}]")
    } else {
        format!("<{spec}>")
    })
}

fn arg_words_of(command: Option<&Value>) -> Result<Vec<String>, String> {
    match present(get(command, "args")?) {
        None => Ok(Vec::new()),
        args => array(args, "map")?.iter().map(arg_word).collect(),
    }
}

fn command_rows(commands: &[Value]) -> Result<Vec<String>, String> {
    let rows = commands
        .iter()
        .map(|c| {
            let c = Some(c);
            let name = get(c, "name")?.cloned();
            let words: Vec<Value> = arg_words_of(c)?.into_iter().map(Value::String).collect();
            let head = join_values(
                std::iter::once(name.as_ref()).chain(words.iter().map(Some)),
                " ",
            );
            Ok(vec![head, cell(get(c, "summary")?)])
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(columns(&rows))
}

/// `c.name.startsWith(prefix)`.
fn starts_with(c: &Value, prefix: &str) -> Result<bool, String> {
    match get(Some(c), "name")? {
        Some(Value::String(name)) => Ok(name.starts_with(prefix)),
        None => Err(type_error(
            "Cannot read properties of undefined (reading 'startsWith')",
        )),
        Some(Value::Null) => Err(type_error(
            "Cannot read properties of null (reading 'startsWith')",
        )),
        Some(_) => Err(type_error("c.name.startsWith is not a function")),
    }
}

fn members(prefix: &str, commands: Option<&Value>) -> Result<Vec<Value>, String> {
    let mut found = Vec::new();
    for c in array(commands, "filter")? {
        if starts_with(c, prefix)? {
            found.push(c.clone());
        }
    }
    Ok(found)
}

fn usage_of(command: Option<&Value>) -> Result<String, String> {
    let name = get(command, "name")?.cloned();
    let mut words: Vec<Option<Value>> = vec![Some(Value::String("Usage: mesa".into())), name];
    words.extend(
        arg_words_of(command)?
            .into_iter()
            .map(|w| Some(Value::String(w))),
    );
    for (flag, f) in entries(Some(
        present(get(command, "flags")?).unwrap_or(&Value::Object(Default::default())),
    ))? {
        if truthy(get(f.as_ref(), "required")?) {
            words.push(Some(Value::String(flag_word_of(
                &flag,
                get(f.as_ref(), "type")?,
            ))));
        }
    }
    words.push(Some(Value::String("[flags]".into())));
    Ok(join_values(words.iter().map(Option::as_ref), " "))
}

fn usage_with_subcommands_of(
    command: Option<&Value>,
    commands: Option<&Value>,
) -> Result<String, String> {
    let prefix = format!("{} ", js_string(get(command, "name")?));
    let subs = members(&prefix, commands)?;
    let usage = usage_of(command)?;
    if subs.is_empty() {
        return Ok(usage);
    }
    let mut lines = vec![usage, String::new(), "Subcommands:".into()];
    lines.extend(command_rows(&subs)?);
    Ok(lines.join("\n"))
}

/// Port of `flagWord` (`src/help/usage.ts:7`).
pub fn flag_word(name: String, r#type: Value) -> Result<Value, String> {
    Ok(Value::String(flag_word_of(&name, Some(&r#type))))
}

/// Port of `argWords` (`src/help/usage.ts:16`).
pub fn arg_words(command: Value) -> Result<Value, String> {
    Ok(Value::Array(
        arg_words_of(Some(&command))?
            .into_iter()
            .map(Value::String)
            .collect(),
    ))
}

/// Port of `usage` (`src/help/usage.ts:35`).
pub fn usage(command: Value) -> Result<Value, String> {
    usage_of(Some(&command)).map(Value::String)
}

/// Port of `mainHelp` (`src/help/usage.ts:44`).
pub fn main_help(commands: Value, globals: Value) -> Result<String, String> {
    let mut lines = vec![
        "Usage: mesa [global flags] <command> [flags]".to_string(),
        String::new(),
        "Commands:".into(),
    ];
    lines.extend(command_rows(array(Some(&commands), "map")?)?);
    lines.push(String::new());
    lines.push("Global flags (before or after the command):".into());
    lines.extend(flag_rows(Some(&globals))?);
    Ok(lines.join("\n"))
}

/// Port of `usageWithSubcommands` (`src/help/usage.ts:57`).
pub fn usage_with_subcommands(command: Value, commands: Value) -> Result<String, String> {
    usage_with_subcommands_of(Some(&command), Some(&commands))
}

/// Port of `commandHelp` (`src/help/usage.ts:64`).
pub fn command_help(command: Value, commands: Value, globals: Value) -> Result<String, String> {
    let command = Some(&command);
    let empty = Value::Object(Default::default());
    let own = present(get(command, "flags")?).unwrap_or(&empty);
    let mut lines = vec![
        usage_with_subcommands_of(command, Some(&commands))?,
        String::new(),
        cell(get(command, "summary")?),
        String::new(),
        "Flags:".into(),
    ];
    let own_rows = flag_rows(Some(own))?;
    if own_rows.is_empty() {
        lines.push("  (none)".into());
    } else {
        lines.extend(own_rows);
    }
    lines.push(String::new());
    lines.push("Global flags:".into());
    lines.extend(flag_rows(Some(&globals))?);
    Ok(lines.join("\n"))
}

/// Port of `groupUsage` (`src/help/usage.ts:84`).
pub fn group_usage(word: String, commands: Value) -> Result<String, String> {
    let group = members(&format!("{word} "), Some(&commands))?;
    if group.is_empty() {
        return Ok(format!(
            "Unknown command: {word}. Run mesa --help for the list."
        ));
    }
    let mut lines = vec![
        format!("Usage: mesa {word} <subcommand> [flags]"),
        String::new(),
        "Subcommands:".into(),
    ];
    lines.extend(command_rows(&group)?);
    Ok(lines.join("\n"))
}
