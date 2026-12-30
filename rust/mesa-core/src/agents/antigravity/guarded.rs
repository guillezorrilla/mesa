//! Antigravity held to answering. It cannot turn off search_web by a setting, and can skip workspace
//! hooks in an untrusted folder, so only the hook set that denies every tool hands it what it is
//! asked, once per run: with no guard there is no question, and the run fails.

use std::path::Path;

use crate::agents::ask::answered;
use crate::agents::command::label;
use crate::cli::output::Failure;
use crate::shared::process::shell_word;
use crate::vault::kept_git::private_folder;
use serde_json::json;

/// Names the file with the question to the guard.
const INPUT: &str = "MESA_ASK_INPUT";

const REFUSED: &str =
    "Antigravity did not load the guard that denies its tools. Choose another agent.";

/// The settings for a text-only ask: ask before every tool, and deny files, commands and MCP
/// servers. search_web stays, which only the guard's hook denies.
pub(crate) const SETTINGS: &str = r#"{"agentMode":"","toolPermission":"request-review","permissions":{"allow":[],"deny":["command(*)","read_file(*)","write_file(*)","edit_file(*)","mcp(*)","read_url(*)","execute_url(*)"]}}"#;

/// What starts `agy` for one answer to `prompt`.
pub(crate) fn args<'a>(prompt: &'a str, log: &'a str) -> [&'a str; 13] {
    [
        "--no-server",
        "--disable-slash-commands",
        "--mode",
        "plan",
        "--sandbox",
        "--settings",
        SETTINGS,
        "--log-file",
        log,
        "--print",
        prompt,
        "--output-format",
        "json",
    ]
}

/// Puts the guard in `folder`, where the run starts.
pub(crate) fn install(folder: &Path) -> Result<(), Failure> {
    private_folder(folder)?;
    let hooks = json!({"mesa-answer-only": {
        "PreInvocation": [{"type": "command", "command":
            r#"if test -s "$MESA_ASK_INPUT"; then cat "$MESA_ASK_INPUT" && : > "$MESA_ASK_INPUT"; else printf '{}'; fi"#}],
        "PreToolUse": [{"matcher": ".*", "hooks": [
            {"type": "command", "command": r#"printf '%s' '{"decision":"deny"}'"#}
        ]}]
    }});
    crate::shared::state::written(
        &folder.join("hooks.json"),
        hooks.to_string().as_bytes(),
        0o600,
    )
}

/// `input` as the guard hands it over.
pub(crate) fn context(input: &str) -> String {
    json!({"injectSteps": [{"userMessage": input}]}).to_string()
}

/// `command` in a shell, its answer in `output` only when the guard took `input`.
pub(crate) fn launch(command: &str, input: &str, output: &str) -> String {
    let input = shell_word(input);
    let output = shell_word(output);
    let script = format!(
        "MESA_ASK_INPUT={input} {command} </dev/null >{output} && \\
         {{ test -f {input} && test ! -s {input} || \\
         {{ : >{output}; echo '{REFUSED}' >&2; exit 1; }}; }}"
    );
    format!("exec /bin/sh -c {}", shell_word(&script))
}

/// What Antigravity answers to `prompt` behind the guard in `folder`.
pub(crate) fn ask(
    folder: &Path,
    prompt: &str,
    seconds: u64,
    stopped: &dyn Fn() -> bool,
) -> Result<String, Failure> {
    install(&folder.join(".agents"))?;
    let id = crate::shared::state::uuid().ok_or_else(|| Failure::internal("no random name"))?;
    let (input, log) = (folder.join(&id), folder.join(format!("{id}.log")));
    let prompt = context(prompt);
    crate::shared::state::written(&input, prompt.as_bytes(), 0o600)?;
    let ran = crate::shared::process::exec_with(
        "agy",
        &args(
            "Answer the question using only the supplied text.",
            &log.to_string_lossy(),
        ),
        seconds,
        None,
        Some(&folder.to_string_lossy()),
        &[("MESA_SESSION_ID", ""), (INPUT, &input.to_string_lossy())],
        stopped,
    );
    // The guard empties it as it hands it over.
    let taken = std::fs::metadata(&input).is_ok_and(|file| file.len() == 0);
    let _ = std::fs::remove_file(&input);
    let _ = std::fs::remove_file(&log);
    let said = answered(label("antigravity"), seconds, ran)?;
    if !taken {
        return Err(Failure::internal(REFUSED));
    }
    words(&said)
}

/// The words of the JSON that Antigravity prints.
pub(crate) fn words(said: &str) -> Result<String, Failure> {
    let parsed =
        crate::agents::reading::run_result::antigravity(said).map_err(Failure::internal)?;
    let text = |key: &str| parsed.get(key).and_then(|v| v.as_str()).unwrap_or_default();
    let none = "Antigravity CLI gave no answer";
    if parsed.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        let why = Some(text("reason")).filter(|why| !why.is_empty());
        return Err(Failure::internal(why.unwrap_or(none)));
    }
    match text("output") {
        said if said.trim().is_empty() => Err(Failure::internal(none)),
        said => Ok(said.to_owned()),
    }
}

#[test]
fn requires_workspace_guard() {
    let folder = std::env::temp_dir().join(format!("mesa-logs-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let input = folder.join("sample.input");
    let output = folder.join("sample.json");
    let sample = context("an invented error");
    std::fs::write(&input, &sample).unwrap();
    let run = |command: &str| {
        let line = launch(command, input.to_str().unwrap(), output.to_str().unwrap());
        let line = crate::sessions::start::launch::window_command(
            "antigravity",
            "run",
            &line,
            "umask 077; ",
        );
        assert!(!line.contains("invented"));
        std::process::Command::new("/bin/sh")
            .args(["-c", &line])
            .output()
            .unwrap()
    };
    // A fresh profile with no trusted hooks: even a successful agent must fail closed.
    let skipped = run("sh -c 'cat; echo reply'");
    assert!(!skipped.status.success());
    assert!(std::fs::read(&output).unwrap().is_empty());
    assert_eq!(std::fs::read_to_string(&input).unwrap(), sample);

    install(&folder).unwrap();
    let file = folder.join("hooks.json");
    let config: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let guard = &config["mesa-answer-only"];
    let tools = &guard["PreToolUse"][0];
    assert_eq!(tools["matcher"], ".*");
    let deny = tools["hooks"][0]["command"].as_str().unwrap();
    let denied = std::process::Command::new("/bin/sh")
        .args(["-c", deny])
        .output()
        .unwrap();
    assert_eq!(denied.stdout, br#"{"decision":"deny"}"#);
    let inject = guard["PreInvocation"][0]["command"].as_str().unwrap();
    assert!(
        run(&format!("sh -c {}", shell_word(inject)))
            .status
            .success()
    );
    assert_eq!(std::fs::read_to_string(&output).unwrap(), sample);
    assert!(std::fs::read(&input).unwrap().is_empty());
    for path in [input, output, file] {
        std::fs::remove_file(path).unwrap();
    }
    std::fs::remove_dir(folder).unwrap();
}
