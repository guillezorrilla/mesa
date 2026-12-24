//! A project's log files (logs/log-files.ts, tee.ts): the one a service writes, the ones kept in the
//! registry and those its checkout ignores.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, usage_error};

const SUGGESTED: usize = 20;

pub(super) fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// log-files.ts `FILE_NAME`: `/^[A-Za-z0-9][\w.-]{0,99}$/`.
pub fn is_log_file_name(name: &str) -> bool {
    let b = name.as_bytes();
    b.first().is_some_and(u8::is_ascii_alphanumeric)
        && b.len() <= 100
        && b[1..]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
}

/// service.ts `file`: where the project's service `name` keeps its output (its path, and the
/// answer), its folder made unless `make` is false (logFile, logFileName).
pub(super) fn file(
    call: &Call,
    entry: &Value,
    name: &str,
    make: bool,
) -> Result<(String, Value), ExitCode> {
    if !is_log_file_name(name) || name.ends_with(".log") {
        let message = format!(
            "{name} is not a log file name: letters, digits, dots, dashes and underscores, without .log"
        );
        return Err(usage_error(call.json, &message));
    }
    let project = entry["name"].as_str().unwrap_or_default();
    let dir = format!(
        "{}/{project}",
        crate::profile::context::path_of(call, "serverLogs")
    );
    if make {
        use std::os::unix::fs::DirBuilderExt;
        if let Err(e) = std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
        {
            let message = crate::shared::state::node_error(&e, "mkdir", &dir);
            return Err(fail(call.json, "internal", &message));
        }
    }
    let path = format!("{dir}/{name}.log");
    let made = json!({"path": path, "source": format!("file:{name}")});
    Ok((path, made))
}

/// tee.ts `teeArgv`.
pub fn tee_argv(file: &str, command: &[String]) -> Vec<String> {
    let line: Vec<String> = command
        .iter()
        .map(|w| crate::shared::process::shell_word(w))
        .collect();
    let mut argv: Vec<String> = [
        "sh",
        "-c",
        r#"log=$1; line=$2; shift 2; umask 077; : >>"$log" && chmod 600 "$log"; [ -t 0 ] || exec </dev/null; if script --version >/dev/null 2>&1; then exec script -q -a -e -f -c "$line" "$log"; fi; exec script -q -a -F "$log" "$@""#,
        "sh",
        file,
    ]
    .map(str::to_owned)
    .to_vec();
    argv.push(line.join(" "));
    argv.extend(command.iter().cloned());
    argv
}

/// log-files.ts `suggestedLogFiles`: the checkout's gitignored `*.log` files outside node_modules.
// shortcut: git that cannot start, runs past 5 s, or prints non-UTF-8 is read as none, as core
// reads a failed run; a non-UTF-8 path would read differently in node.
pub(super) fn suggested(dir: &str, known: &[String]) -> Vec<String> {
    let args = [
        "-C",
        dir,
        "ls-files",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--",
        "*.log",
        ":(exclude,glob)**/node_modules/**",
    ];
    let Some(ran) = crate::shared::process::run("git", &args, 5).filter(|r| r.ok) else {
        return Vec::new();
    };
    ran.stdout
        .split('\n')
        .filter(|p| !p.is_empty())
        .map(|p| Path::new(dir).join(p).to_string_lossy().into_owned())
        .filter(|p| !known.contains(p))
        .take(SUGGESTED)
        .collect()
}

/// log-files.ts `changeLogFiles` through `updateRegistry`: the list the project has after.
pub(super) fn change_log_files(
    call: &Call,
    name: &str,
    path: &str,
    add: bool,
) -> Result<Vec<String>, crate::cli::output::Failure> {
    let registry = crate::profile::context::path_of(call, "registry");
    crate::projects::registry::change_registry(Path::new(&registry), |entries| {
        let mut files = Vec::new();
        for entry in entries.iter_mut().filter(|e| e["name"] == name) {
            let mut kept: Vec<String> = strings(&entry["logFiles"]);
            kept.retain(|f| f != path);
            if add {
                kept.push(path.to_owned());
            }
            // RegistrySchema keeps each entry an object.
            if let Some(map) = entry.as_object_mut() {
                map.shift_remove("logFiles");
                if !kept.is_empty() {
                    map.insert("logFiles".into(), json!(kept));
                }
            }
            files = kept;
        }
        Ok(files)
    })?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_file_name_is_a_plain_one() {
        assert!(is_log_file_name("a.b-c_d") && !is_log_file_name("-a") && !is_log_file_name("a/b"));
    }
}
