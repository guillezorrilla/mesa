//! The recorded cases of `src/profile/paths.ts` (cases.jsonl, what the TypeScript returned and threw)
//! against this port, each argument as the JS bridge handed it over.

use serde_json::Value;

#[test]
fn matches_its_recording() {
    recorded_cases::run(concat!(env!("CARGO_MANIFEST_DIR"), "/cases.jsonl"), call);
}

/// The port's function `name` on the recorded `args`.
fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    match name {
        "profilesDir" => profiles_dir(args).map(Value::String),
        "resolveProfileName" => resolve_profile_name(args).map(Value::String),
        "fitsUnixSocket" => fits_unix_socket(args).map(Value::Bool),
        "appProfileFile" => app_profile_file(args).map(Value::String),
        "tmuxSocketOf" => tmux_socket_of(args).map(Value::String),
        "profileOfTmuxSocket" => {
            profile_of_tmux_socket(args).and_then(|text| recorded_cases::decode(&text))
        }
        "profilePaths" => profile_paths(args).and_then(|text| recorded_cases::decode(&text)),
        other => panic!("no port of {other}"),
    }
}

/// `profilesDir`.
fn profiles_dir(args: &[Value]) -> Result<String, String> {
    let home = recorded_cases::string(args, 0)?;
    let out = profile_paths::port::profiles_dir(home)?;
    Ok(out)
}

/// `resolveProfileName`.
fn resolve_profile_name(args: &[Value]) -> Result<String, String> {
    let flag = recorded_cases::opt_string(args, 0)?;
    let env = recorded_cases::json(args, 1);
    let env = profile_paths::js::from_json(&env)?;
    let out = profile_paths::port::resolve_profile_name(flag, env)?;
    Ok(out)
}

/// `fitsUnixSocket`.
fn fits_unix_socket(args: &[Value]) -> Result<bool, String> {
    let path = recorded_cases::string(args, 0)?;
    let out = profile_paths::port::fits_unix_socket(path)?;
    Ok(out)
}

/// `appProfileFile`.
fn app_profile_file(args: &[Value]) -> Result<String, String> {
    let home = recorded_cases::string(args, 0)?;
    let out = profile_paths::port::app_profile_file(home)?;
    Ok(out)
}

/// `tmuxSocketOf`.
fn tmux_socket_of(args: &[Value]) -> Result<String, String> {
    let profile = recorded_cases::string(args, 0)?;
    let out = profile_paths::port::tmux_socket_of(profile)?;
    Ok(out)
}

/// `profileOfTmuxSocket`.
fn profile_of_tmux_socket(args: &[Value]) -> Result<String, String> {
    let socket = recorded_cases::string(args, 0)?;
    let out = profile_paths::port::profile_of_tmux_socket(socket)?;
    profile_paths::js::to_json(&out)
}

/// `profilePaths`.
fn profile_paths(args: &[Value]) -> Result<String, String> {
    let home = recorded_cases::string(args, 0)?;
    let profile = recorded_cases::string(args, 1)?;
    let out = profile_paths::port::profile_paths(home, profile)?;
    profile_paths::js::to_json(&out)
}
