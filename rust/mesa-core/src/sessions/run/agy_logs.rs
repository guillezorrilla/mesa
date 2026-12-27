//! Antigravity can skip workspace hooks in an untrusted folder. Only the hook set
//! that denies tools (including search_web) receives the log context, once per run.

use std::path::Path;

use crate::cli::output::Failure;
use crate::shared::process::shell_word;
use serde_json::json;

pub(super) fn install(folder: &Path) -> Result<(), Failure> {
    let hooks = json!({"mesa-cloud-logs": {
        "PreInvocation": [{"type": "command", "command":
            r#"if test -s "$MESA_LOG_INPUT"; then cat "$MESA_LOG_INPUT" && : > "$MESA_LOG_INPUT"; else printf '{}'; fi"#}],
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

pub(super) fn context(input: &str) -> String {
    json!({"injectSteps": [{"userMessage": input}]}).to_string()
}

pub(super) fn launch(command: &str, input: &str, output: &str) -> String {
    let input = shell_word(input);
    let output = shell_word(output);
    let script = format!(
        "MESA_LOG_INPUT={input} {command} </dev/null >{output} && \\
         {{ test -f {input} && test ! -s {input} || \\
         {{ : >{output}; echo 'Antigravity did not load the Cloud logs guard. Choose another agent.' >&2; exit 1; }}; }}"
    );
    format!("exec /bin/sh -c {}", shell_word(&script))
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
    let guard = &config["mesa-cloud-logs"];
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
