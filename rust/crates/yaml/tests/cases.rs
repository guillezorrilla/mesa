//! The recorded cases of `src/lib/yaml-text.ts` (cases.jsonl, what the TypeScript returned and threw)
//! against this port, each argument as the JS bridge handed it over.

use serde_json::Value;

#[test]
fn matches_its_recording() {
    recorded_cases::run(concat!(env!("CARGO_MANIFEST_DIR"), "/cases.jsonl"), call);
}

/// The port's function `name` on the recorded `args`.
fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    match name {
        "yamlValue" => yaml_value(args).and_then(|text| recorded_cases::decode(&text)),
        "setYamlText" => set_yaml_text(args).and_then(|text| recorded_cases::decode(&text)),
        "yamlText" => yaml_text(args).map(Value::String),
        other => panic!("no port of {other}"),
    }
}

/// `yamlValue`.
fn yaml_value(args: &[Value]) -> Result<String, String> {
    let file = recorded_cases::string(args, 0)?;
    let text = recorded_cases::string(args, 1)?;
    let out = yaml::port::yaml_value(file, text)?;
    recorded_cases::to_json(&out)
}

/// `setYamlText`.
fn set_yaml_text(args: &[Value]) -> Result<String, String> {
    let file = recorded_cases::string(args, 0)?;
    let text = recorded_cases::string(args, 1)?;
    let dotted = recorded_cases::string(args, 2)?;
    let value = recorded_cases::json(args, 3);
    let value = recorded_cases::from_json(&value)?;
    let out = yaml::port::set_yaml_text(file, text, dotted, value)?;
    recorded_cases::to_json(&out)
}

/// `yamlText`.
fn yaml_text(args: &[Value]) -> Result<String, String> {
    let data = recorded_cases::json(args, 0);
    let header = recorded_cases::opt_string(args, 1)?;
    let data = recorded_cases::from_json(&data)?;
    let out = yaml::port::yaml_text(data, header)?;
    Ok(out)
}
