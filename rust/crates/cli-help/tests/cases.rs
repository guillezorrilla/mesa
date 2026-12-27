//! The recorded cases of `src/help/usage.ts` (cases.jsonl, what the TypeScript returned and threw)
//! against this port, each argument as the JS bridge handed it over.

use serde_json::Value;

#[test]
fn matches_its_recording() {
    recorded_cases::run(concat!(env!("CARGO_MANIFEST_DIR"), "/cases.jsonl"), call);
}

/// The port's function `name` on the recorded `args`.
fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    match name {
        "flagWord" => flag_word(args).and_then(|text| recorded_cases::decode(&text)),
        "argWords" => arg_words(args).and_then(|text| recorded_cases::decode(&text)),
        "usage" => usage(args).and_then(|text| recorded_cases::decode(&text)),
        "mainHelp" => main_help(args).map(Value::String),
        "usageWithSubcommands" => usage_with_subcommands(args).map(Value::String),
        "commandHelp" => command_help(args).map(Value::String),
        "groupUsage" => group_usage(args).map(Value::String),
        other => panic!("no port of {other}"),
    }
}

/// `flagWord`.
fn flag_word(args: &[Value]) -> Result<String, String> {
    let name = recorded_cases::string(args, 0)?;
    let r#type = recorded_cases::json(args, 1);
    let r#type = recorded_cases::from_json(&r#type)?;
    let out = cli_help::port::flag_word(name, r#type)?;
    recorded_cases::to_json(&out)
}

/// `argWords`.
fn arg_words(args: &[Value]) -> Result<String, String> {
    let command = recorded_cases::json(args, 0);
    let command = recorded_cases::from_json(&command)?;
    let out = cli_help::port::arg_words(command)?;
    recorded_cases::to_json(&out)
}

/// `usage`.
fn usage(args: &[Value]) -> Result<String, String> {
    let command = recorded_cases::json(args, 0);
    let command = recorded_cases::from_json(&command)?;
    let out = cli_help::port::usage(command)?;
    recorded_cases::to_json(&out)
}

/// `mainHelp`.
fn main_help(args: &[Value]) -> Result<String, String> {
    let commands = recorded_cases::json(args, 0);
    let globals = recorded_cases::json(args, 1);
    let commands = recorded_cases::from_json(&commands)?;
    let globals = recorded_cases::from_json(&globals)?;
    let out = cli_help::port::main_help(commands, globals)?;
    Ok(out)
}

/// `usageWithSubcommands`.
fn usage_with_subcommands(args: &[Value]) -> Result<String, String> {
    let command = recorded_cases::json(args, 0);
    let commands = recorded_cases::json(args, 1);
    let command = recorded_cases::from_json(&command)?;
    let commands = recorded_cases::from_json(&commands)?;
    let out = cli_help::port::usage_with_subcommands(command, commands)?;
    Ok(out)
}

/// `commandHelp`.
fn command_help(args: &[Value]) -> Result<String, String> {
    let command = recorded_cases::json(args, 0);
    let commands = recorded_cases::json(args, 1);
    let globals = recorded_cases::json(args, 2);
    let command = recorded_cases::from_json(&command)?;
    let commands = recorded_cases::from_json(&commands)?;
    let globals = recorded_cases::from_json(&globals)?;
    let out = cli_help::port::command_help(command, commands, globals)?;
    Ok(out)
}

/// `groupUsage`.
fn group_usage(args: &[Value]) -> Result<String, String> {
    let word = recorded_cases::string(args, 0)?;
    let commands = recorded_cases::json(args, 1);
    let commands = recorded_cases::from_json(&commands)?;
    let out = cli_help::port::group_usage(word, commands)?;
    Ok(out)
}
