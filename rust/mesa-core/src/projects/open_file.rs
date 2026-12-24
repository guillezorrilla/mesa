//! `files open` and `files editors`: the one place that decides whether a file opens in Mesa or in
//! the person's own editor (`editor.openIn`, ADR-0013), and that starts that editor. An editor that
//! does not start never loses the click: the file opens in Mesa, the answer saying why.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::files::{Refusal, checked_file, line_flag};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, say_data, usage_error};
use crate::shared::process::Outcome;

const EXTERNAL: &str = "external";
const MESA: &str = "mesa";
/// Mesa shows these itself, whatever the setting.
const IMAGES: [&str; 10] = [
    "avif", "bmp", "gif", "heic", "ico", "jpeg", "jpg", "png", "svg", "webp",
];

pub fn answer(call: &Call) -> Option<ExitCode> {
    match call.name.as_str() {
        "files editors" => {
            let home = std::env::home_dir().unwrap_or_default();
            let found = editors(&home.to_string_lossy(), &|path| Path::new(path).is_file());
            let text = found
                .iter()
                .map(|e| format!("{}: {}", text_of(e, "name"), text_of(&e["argv"], 0)))
                .collect::<Vec<_>>()
                .join("\n");
            let text = if text.is_empty() {
                "no editor Mesa knows is on this machine".to_owned()
            } else {
                text
            };
            Some(say_data(call.json, &json!({"editors": found}), &text))
        }
        "files open" => Some(open(call)?.unwrap_or_else(|code| code)),
        _ => None,
    }
}

fn text_of(value: &Value, index: impl serde_json::value::Index) -> &str {
    value[index].as_str().unwrap_or_default()
}

fn open(call: &Call) -> Option<Result<ExitCode, ExitCode>> {
    let json = call.json;
    let asked = call.values.value("in");
    if asked.is_some_and(|a| a != MESA && a != EXTERNAL) {
        return Some(Err(usage_error(json, "--in must be mesa or external")));
    }
    if asked.is_some() && call.values.given("other") {
        return Some(Err(usage_error(json, "pass --in or --other, not both")));
    }
    let line = match line_flag(call)? {
        Ok(line) => line,
        Err(code) => return Some(Err(code)),
    };
    let project = call.one("project")?;
    let checkout = match crate::git::command::selected_checkout(call, project)? {
        Ok(checkout) => checkout,
        Err(code) => return Some(Err(code)),
    };
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(Err(code)),
    };
    let path = call.one("path")?;
    let root = checkout["path"].as_str()?.to_owned();
    let file = match checked_file(&root, path)? {
        Ok(file) => file,
        Err((code, message)) => return Some(Err(fail(json, code, &message))),
    };
    let argv: Vec<String> = config["editor"][EXTERNAL]
        .as_array()?
        .iter()
        .filter_map(|word| word.as_str().map(str::to_owned))
        .collect();
    let own = crate::projects::registry::project_named(call, project);
    let set = own
        .as_ref()
        .and_then(|own| own.pointer("/editor/openIn"))
        .unwrap_or(&config["editor"]["openIn"])
        .as_str()
        .unwrap_or(MESA);
    // A project that asks for an editor this person has not chosen opens in Mesa.
    let set = if argv.is_empty() { MESA } else { set };
    let other = if set == MESA { EXTERNAL } else { MESA };
    let wanted = match asked {
        Some(asked) => asked,
        None if call.values.given("other") => other,
        None => set,
    };
    let mut data = json!({"checkout": checkout, "path": path, "in": MESA, "opened": false});
    if let Some(line) = line {
        data["line"] = json!(line);
    }
    if wanted == EXTERNAL && !mesa_shows(&file) {
        match start(&argv, &root, &file, line.unwrap_or(1)) {
            Ok(()) => {
                data["in"] = json!(EXTERNAL);
                data["opened"] = json!(true);
                let text = format!("opened {path} in {}", argv[0]);
                return Some(Ok(say_data(json, &data, &text)));
            }
            Err((_, why)) => data["error"] = json!(why),
        }
    }
    let failed = data["error"].as_str().map(|why| format!("{why}\n"));
    let mut text = format!("{}{path} opens in Mesa", failed.unwrap_or_default());
    // The app opens the file itself; anyone else has its window asked to.
    if !call.values.given("decide") {
        if let Err(failure) = show(call, project, &checkout, path, line) {
            return Some(Err(failure.answer(json)));
        }
        data["opened"] = json!(true);
        text = text.replace("opens in Mesa", "opened in Mesa");
    }
    Some(Ok(say_data(json, &data, &text)))
}

/// Whether Mesa opens `file` whatever the setting: an image, or a file that is not text.
fn mesa_shows(file: &str) -> bool {
    use std::io::Read;
    let extension = Path::new(file).extension().and_then(|e| e.to_str());
    if extension.is_some_and(|e| IMAGES.contains(&e.to_ascii_lowercase().as_str())) {
        return true;
    }
    let mut start = Vec::new();
    std::fs::File::open(file)
        .and_then(|file| file.take(8192).read_to_end(&mut start))
        .is_ok_and(|_| start.contains(&0))
}

/// Runs the editor's argv on `file`, never through a shell.
fn start(argv: &[String], root: &str, file: &str, line: u64) -> Result<(), Refusal> {
    let Some((program, rest)) = argv.split_first() else {
        let message = "no editor is chosen: set editor.external, or choose one in Settings, Files";
        return Err(("usage", message.to_owned()));
    };
    // A checkout holds what an agent wrote: its files are never the program.
    let actual = std::fs::canonicalize(program);
    let inside = std::fs::canonicalize(root)
        .is_ok_and(|root| actual.is_ok_and(|actual| actual.starts_with(root)));
    if inside {
        let message = "the editor cannot be a program inside the checkout".to_owned();
        return Err(("usage", message));
    }
    let args: Vec<String> = rest
        .iter()
        // The line first: a file's own name may hold `{line}`.
        .map(|arg| {
            arg.replace("{line}", &line.to_string())
                .replace("{file}", file)
        })
        .collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match crate::shared::process::exec_at(program, &args, 5, None, Some(root)) {
        Some(Outcome::Done(_)) => Ok(()),
        Some(Outcome::Missing(why) | Outcome::TimedOut(why) | Outcome::Failed(why)) => {
            Err(("internal", format!("{program} did not open: {why}")))
        }
        None => Err(("internal", format!("{program} did not open"))),
    }
}

/// Asks the app to show the file (`parseFileUri` in packages/core/src/files/uri.ts reads the link).
fn show(
    call: &Call,
    project: &str,
    checkout: &Value,
    path: &str,
    line: Option<u64>,
) -> Result<(), Failure> {
    use crate::shared::net::http::encode_uri_component as encode;
    crate::shared::system::needs_mac("opening a file in the app")?;
    let profile = crate::profile::context::name(call).unwrap_or_default();
    let mut url = format!(
        "mesa://file/{}/{}?checkout={}&profile={}",
        encode(project),
        encode(path),
        encode(text_of(checkout, "path")),
        encode(&profile),
    );
    if let Some(line) = line {
        url.push_str(&format!("&line={line}"));
    }
    let ran = crate::shared::process::run("/usr/bin/open", &[&url], 5);
    match ran {
        Some(ran) if ran.ok => Ok(()),
        ran => {
            let why = ran.as_ref().and_then(|ran| ran.detail());
            let why = why.unwrap_or("/usr/bin/open did not answer");
            let message = format!("the Mesa app did not open: {why}");
            Err(Failure::new("internal", message))
        }
    }
}

/// The editors Mesa knows that `exists` finds, each with the argv that opens a file at its line.
fn editors(home: &str, exists: &dyn Fn(&str) -> bool) -> Vec<Value> {
    const KNOWN: [(&str, &str, &str, &str, bool); 3] = [
        (
            "vscode",
            "VS Code",
            "code",
            "Visual Studio Code.app/Contents/Resources/app/bin/code",
            true,
        ),
        (
            "cursor",
            "Cursor",
            "cursor",
            "Cursor.app/Contents/Resources/app/bin/cursor",
            true,
        ),
        ("zed", "Zed", "zed", "Zed.app/Contents/MacOS/cli", false),
    ];
    KNOWN
        .iter()
        .filter_map(|(id, name, command, bundle, goto)| {
            let places = [
                format!("/Applications/{bundle}"),
                format!("{home}/Applications/{bundle}"),
                format!("/opt/homebrew/bin/{command}"),
                format!("/usr/local/bin/{command}"),
                format!("{home}/.local/bin/{command}"),
                format!("/usr/bin/{command}"),
            ];
            let program = places.into_iter().find(|path| exists(path))?;
            let argv = if *goto {
                json!([program, "-g", "{file}:{line}"])
            } else {
                json!([program, "{file}:{line}"])
            };
            Some(json!({"id": id, "name": name, "argv": argv}))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::editors;
    use serde_json::json;

    #[test]
    fn a_known_editor_is_found_at_its_first_path() {
        let has = |path: &str| {
            [
                "/usr/local/bin/code",
                "/home/ada/Applications/Zed.app/Contents/MacOS/cli",
            ]
            .contains(&path)
        };
        assert_eq!(
            editors("/home/ada", &has),
            [
                json!({"id": "vscode", "name": "VS Code",
                    "argv": ["/usr/local/bin/code", "-g", "{file}:{line}"]}),
                json!({"id": "zed", "name": "Zed",
                    "argv": ["/home/ada/Applications/Zed.app/Contents/MacOS/cli", "{file}:{line}"]}),
            ]
        );
        assert!(editors("/home/ada", &|_| false).is_empty());
    }
}
