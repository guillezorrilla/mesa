//! The recorded cases of `src/lib/format.ts` (cases.jsonl, what the TypeScript returned and threw)
//! against this port, each argument as the JS bridge handed it over.

use serde_json::Value;

#[test]
fn matches_its_recording() {
    recorded_cases::run(concat!(env!("CARGO_MANIFEST_DIR"), "/cases.jsonl"), call);
}

/// The port's function `name` on the recorded `args`.
fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    match name {
        "counted" => counted(args).map(Value::String),
        "duration" => duration(args).map(Value::String),
        "usd" => usd(args).map(Value::String),
        "money" => money(args).map(Value::String),
        "excludedNote" => excluded_note(args).map(Value::String),
        "unreadNote" => unread_note(args).map(Value::String),
        "listPrice" => list_price(args).map(Value::String),
        "odds" => odds(args).map(Value::String),
        "percent" => percent(args).map(Value::String),
        "formatBytes" => format_bytes(args).map(Value::String),
        "firstLine" => first_line(args).map(Value::String),
        other => panic!("no port of {other}"),
    }
}

/// `counted`.
fn counted(args: &[Value]) -> Result<String, String> {
    let n = recorded_cases::json(args, 0);
    let noun = recorded_cases::string(args, 1)?;
    let n = recorded_cases::from_json(&n)?;
    let out = format::port::counted(n, noun)?;
    Ok(out)
}

/// `duration`.
fn duration(args: &[Value]) -> Result<String, String> {
    let seconds = recorded_cases::number(args, 0)?;
    let out = format::port::duration(seconds)?;
    Ok(out)
}

/// `usd`.
fn usd(args: &[Value]) -> Result<String, String> {
    let value = recorded_cases::number(args, 0)?;
    let places = recorded_cases::opt_number(args, 1)?;
    let out = format::port::usd(value, places)?;
    Ok(out)
}

/// `money`.
fn money(args: &[Value]) -> Result<String, String> {
    let value = recorded_cases::json(args, 0);
    let value = recorded_cases::from_json(&value)?;
    let out = format::port::money(value)?;
    Ok(out)
}

/// `excludedNote`.
fn excluded_note(args: &[Value]) -> Result<String, String> {
    let sessions = recorded_cases::number(args, 0)?;
    let out = format::port::excluded_note(sessions)?;
    Ok(out)
}

/// `unreadNote`.
fn unread_note(args: &[Value]) -> Result<String, String> {
    let unread = recorded_cases::json(args, 0);
    let unread = recorded_cases::from_json(&unread)?;
    let out = format::port::unread_note(unread)?;
    Ok(out)
}

/// `listPrice`.
fn list_price(args: &[Value]) -> Result<String, String> {
    let cost_usd = recorded_cases::opt_number(args, 0)?;
    let out = format::port::list_price(cost_usd)?;
    Ok(out)
}

/// `odds`.
fn odds(args: &[Value]) -> Result<String, String> {
    let value = recorded_cases::number(args, 0)?;
    let out = format::port::odds(value)?;
    Ok(out)
}

/// `percent`.
fn percent(args: &[Value]) -> Result<String, String> {
    let share = recorded_cases::number(args, 0)?;
    let out = format::port::percent(share)?;
    Ok(out)
}

/// `formatBytes`.
fn format_bytes(args: &[Value]) -> Result<String, String> {
    let bytes = recorded_cases::number(args, 0)?;
    let out = format::port::format_bytes(bytes)?;
    Ok(out)
}

/// `firstLine`.
fn first_line(args: &[Value]) -> Result<String, String> {
    let text = recorded_cases::string(args, 0)?;
    let out = format::port::first_line(text)?;
    Ok(out)
}
