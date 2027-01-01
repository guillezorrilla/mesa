//! The app cases (tests/cases, first recorded from the Node CLI, now kept by hand) as tests of the
//! built binary, one file per first word (tests/app_<family>.rs). Each case runs in a fresh copy of the
//! invented home the recorder had, with its argv and stdin, and its stdout, stderr, exit
//! code and the files it writes in its folder are compared as `rust-anything app replay` compares
//! them: the recording's normalizers on both sides, `[..]` and `...` read as wildcards only in the
//! fields the recording marks wild, and the case's folder shown as [CWD].
//!
//! Nothing real outside the case's folder: no node on PATH, refusing fakes for
//! the tools that act on the machine or the network, MESA_TEST_BIN pointing the absolute paths the
//! binary calls (/bin/launchctl, /usr/bin/curl, ...) into that folder (a debug build only, so the
//! generated files compile to nothing in a release build), a proxy that refuses, and tmux only
//! through a guard that keeps it on the case's own TMUX_TMPDIR.

pub mod audit;
pub mod bots;
pub mod bucket;
pub mod cloud;
pub mod clouds;
pub mod code_hosts;
pub mod company;
pub mod door;
pub mod google;
pub mod http;
pub mod identity;
pub mod machine_moves;
pub mod machines;
pub mod moves;
pub mod phone;
pub mod prs;
pub mod share;
pub mod slack;
pub mod systemd;
pub mod touch;
pub mod trackers;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use regex::Regex;
use serde_json::Value;

pub fn now() -> String {
    let date = Command::new("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%S.000Z"])
        .output()
        .unwrap();
    String::from_utf8(date.stdout).unwrap().trim().to_owned()
}

const CASES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cases");
// Files every case's home starts with, by their path under the home.
const HOME_FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/common/home");
const VAULT_AGENTS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../packages/core/templates/vault-AGENTS.md"
));
// buildConfig's defaults as writeYaml writes them, the vault left to fill in.
const CONFIG: &str = include_str!("config.yaml");
const PROJECTS: [&str; 2] = ["lantern-cove", "my-app"];
// rust-anything's built-in normalizers (src/app.rs, TIMESTAMP and UUID).
const TIMESTAMP: &str = r"\b(?:Mon|Tue|Wed|Thu|Fri|Sat|Sun) (?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec) \d{2} \d{4} \d{2}:\d{2}:\d{2} GMT[+-]\d{4}(?: \([^)\n]*\))?|\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}(?::\d{2}(?:[.,]\d+)?)?(?:Z|[+-]\d{2}:?\d{2})?|\b\d{2}:\d{2}:\d{2}(?:[.,]\d+)?\b";
const UUID: &str =
    r"\b[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}\b";
// Tools the recorder had that would act here, refused; the ones it lacked (claude, codex, agy,
// gcloud) stay absent, as there.
const REFUSED: [&str; 8] = [
    "curl",
    "security",
    "open",
    "caffeinate",
    "brew",
    "pbcopy",
    "afplay",
    "say",
];
// Tools scripted to answer as the recorder's did: gh installed (a seven-character version, as the
// recorder's gh was: doctor's version column is as wide as its longest version) and signed out, an empty
// Keychain (keychain/mac.rs's JXA get and delete find no item, errSecItemNotFound), and a launchd
// that holds no Mesa agent yet and takes bootstrap and bootout (the runner's real one did);
// anything else they are asked is refused.
const SCRIPTED: [(&str, &str); 3] = [
    (
        "launchctl",
        "case \"$1\" in\n\
         \x20 print) exit 113 ;;\n\
         \x20 bootstrap|bootout|kickstart|enable) exit 0 ;;\n\
         esac\n",
    ),
    (
        "gh",
        "case \"$1 $2\" in\n\
         \x20 '--version ') printf 'gh version 2.83.10 (2025-11-04)\\nhttps://github.com/cli/cli/releases/tag/v2.83.10\\n'; exit 0 ;;\n\
         \x20 'auth status') echo 'You are not logged into any GitHub hosts. To log in, run: gh auth login' >&2; exit 1 ;;\n\
         esac\n",
    ),
    (
        "osascript",
        "if [ \"$1 $2 $3\" = '-l JavaScript -e' ] && { [ \"$5\" = get ] || [ \"$5\" = delete ]; }; then\n\
         \x20 echo -25300; exit 0\n\
         fi\n",
    ),
];
// Absolute paths the binary runs through MESA_TEST_BIN that only read, so they run for real.
const READERS: [&str; 9] = [
    "/bin/sh",
    "/bin/zsh",
    "/usr/bin/env",
    "/usr/bin/id",
    // On copies the binary makes for itself.
    "/usr/bin/sqlite3",
    "/usr/bin/uname",
    "/usr/sbin/ioreg",
    "/usr/sbin/scutil",
    "/usr/libexec/PlistBuddy",
];
/// Only for a command that hangs: GitHub's Mac takes over a minute for one that takes 10 s here.
const TIMEOUT: Duration = Duration::from_secs(300);
// What the binary says of a call no unit answers (unanswered.rs).
const UNANSWERED: &str = "is not available in this build";

pub static VERSION: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    let table: Value =
        serde_json::from_str(include_str!("../../../mesa-core/commands.json")).unwrap();
    table["version"].as_str().unwrap().to_owned()
});

pub fn default_channel() -> &'static str {
    if VERSION.contains('-') {
        "beta"
    } else {
        "stable"
    }
}

/// Runs one case and panics with what differs: `unanswered` when no unit answered the call, else `differs` and the parts (status, stdout, stderr, file <path>).
pub fn case(name: &str, args: &[&str], code: i32) {
    let live = Live::new();
    let stdin = std::fs::read(Path::new(CASES).join(format!("{name}.stdin"))).unwrap_or_default();
    let (status, stdout, stderr) = run(args, &stdin, &live.cwd, &live.env());
    stop_tmux(&live.bin, &live.tmux);
    let (home, cwd) = (&live.home, &live.cwd);
    let written = files(cwd);
    let shown =
        |text: &[u8]| home_as_recorded(&redact_cwd(&String::from_utf8_lossy(text), cwd), home);
    let (stdout, stderr) = (shown(&stdout), shown(&stderr));
    assert!(
        !stderr.contains(UNANSWERED) && !stdout.contains(UNANSWERED),
        "unanswered {name}: no unit answered the call"
    );
    let mut problems = Vec::new();
    if status != Some(code) {
        problems.push(format!("status: expected {code}, got {status:?}"));
    }
    let wild = wild_fields(name);
    for (field, actual) in [("stdout", &stdout), ("stderr", &stderr)] {
        let file = Path::new(CASES).join(format!("{name}.{field}"));
        // The version a release raises, so no case changes with it.
        let expected = std::fs::read_to_string(file)
            .unwrap_or_default()
            .replace("[VERSION]", VERSION.as_str())
            .replace("[DEFAULT_CHANNEL]", default_channel());
        if let Some(diff) = differs(&expected, actual, wild.iter().any(|w| w == field)) {
            problems.push(format!("{field}: {diff}"));
        }
    }
    let recorded = files(&Path::new(CASES).join(format!("{name}.out")));
    let mut paired = Vec::new();
    for (path, expected) in &recorded {
        let field = format!("file {}", path.display());
        match pair(path, &written, &paired) {
            None => problems.push(format!("{field}: not written")),
            Some(other) => {
                paired.push(other.clone());
                let actual = shown(&written[&other]);
                let wild = wild.contains(&field);
                if let Some(diff) = differs(&String::from_utf8_lossy(expected), &actual, wild) {
                    problems.push(format!("{field}: {diff}"));
                }
            }
        }
    }
    for path in written.keys().filter(|p| !paired.contains(p)) {
        let field = format!("file {}", path.display());
        problems.push(format!(
            "{field}: written, and the original wrote no such file"
        ));
    }
    let parts: Vec<&str> = problems
        .iter()
        .filter_map(|p| p.split(':').next())
        .collect();
    assert!(
        problems.is_empty(),
        "differs {name} [{}]\n{}",
        parts.join(","),
        problems.join("\n")
    );
}

/// A case's folder for a test that drives the binary itself: the same invented home, fakes and
/// guarded tmux as `case`, kept until the value drops (its tmux servers stopped, its folder gone).
pub struct Live {
    pub root: PathBuf,
    pub home: PathBuf,
    pub cwd: PathBuf,
    pub bin: PathBuf,
    pub tmux: PathBuf,
    /// Which one the binary acts on, whichever runs the case.
    pub system: &'static str,
}

impl Live {
    pub fn new() -> Live {
        let root = base().join(format!("c{}", NEXT.fetch_add(1, Ordering::SeqCst)));
        let live = Live {
            home: root.join("home"),
            cwd: root.join("cwd"),
            bin: root.join("bin"),
            tmux: root.join("tmux"),
            system: "macos",
            root,
        };
        for dir in [&live.cwd, &live.bin, &live.tmux] {
            std::fs::create_dir_all(dir).unwrap();
        }
        copy_tree(template(), &live.home);
        lay_out_home(&live.home);
        fake_tools(&live.bin, &live.root);
        live
    }

    /// The same on Linux, with no user manager yet.
    pub fn linux() -> Live {
        let mut live = Live::new();
        live.system = "linux";
        live
    }

    /// The environment the binary runs in, as `case` gives it.
    pub fn env(&self) -> Vec<(&'static str, std::ffi::OsString)> {
        let path = format!("{}:/usr/bin:/bin", self.bin.display());
        vec![
            ("HOME", self.home.clone().into()),
            ("PATH", path.into()),
            ("MESA_TEST_BIN", self.bin.clone().into()),
            ("TMUX_TMPDIR", self.tmux.clone().into()),
            // The case's own, never this Mac's: no file until `managed` writes one.
            ("MESA_TEST_MANAGED_CONFIG", self.managed_file().into()),
            ("MESA_TEST_SYSTEM", self.system.into()),
            ("NO_COLOR", "1".into()),
            ("TZ", "UTC".into()),
        ]
    }

    /// The binary on `args` in the case's folder and environment alone, for a caller that starts it.
    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_mesa"));
        command
            .args(args)
            .current_dir(&self.cwd)
            .env_clear()
            .envs(self.env());
        command
    }

    /// The binary run on `args` and `stdin` with `extra` added to its environment: its exit
    /// code, stdout and stderr.
    pub fn run(
        &self,
        args: &[&str],
        stdin: &str,
        extra: &[(&str, &str)],
    ) -> (Option<i32>, String, String) {
        let mut env: Vec<(&str, std::ffi::OsString)> = self.env();
        env.extend(extra.iter().map(|(k, v)| (*k, std::ffi::OsString::from(v))));
        let (status, out, err) = run(args, stdin.as_bytes(), &self.cwd, &env);
        let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
        (status, text(out), text(err))
    }

    /// `run` that must exit 0, its stdout read as JSON.
    pub fn json(&self, args: &[&str], extra: &[(&str, &str)]) -> Value {
        let (status, out, err) = self.run(args, "", extra);
        assert_eq!(
            status,
            Some(0),
            "mesa {args:?}\nstdout: {out}\nstderr: {err}"
        );
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("mesa {args:?}: {e}\n{out}"))
    }

    /// What `args` said with --json, a refusal too, `stdin` piped in.
    pub fn said(&self, args: &[&str], stdin: &str, extra: &[(&str, &str)]) -> Value {
        let (_, out, err) = self.run(args, stdin, extra);
        serde_json::from_str(&out).unwrap_or_else(|_| panic!("mesa {args:?}\n{out}\n{err}"))
    }

    /// Doctor's check `name`, of `mesa <args> doctor`.
    pub fn check(&self, args: &[&str], name: &str) -> Option<Value> {
        let said = self.said(&[args, &["doctor", "--json"]].concat(), "", &[]);
        let checks = said["data"]["checks"].as_array();
        let checks = checks.unwrap_or_else(|| panic!("{said}"));
        checks.iter().find(|c| c["name"] == name).cloned()
    }

    /// A fake tool on the case's PATH (and MESA_TEST_BIN), replacing the refusing one.
    pub fn tool(&self, name: &str, body: &str) {
        script(&self.bin.join(name), body);
    }

    /// A native queue that requires a persisted attempt before accepting the message.
    pub fn idle_codex(&self, id: &str) {
        self.tool(
            "tmux",
            &format!(
                r#"case "$*" in
  *list-windows*) printf 'mesa\t0\t@{id}\t123\tcodex\t/\t1\t0\t\t\tlatest\n' ;;
  *) echo "$*" >> "$HOME/unexpected"; exit 97 ;;
esac"#
            ),
        );
        self.tool("codex", r#"if [ "$*" = 'queue --help' ]; then
  echo 'Usage: codex queue --thread <THREAD> --message <TEXT>'; exit 0
fi
if [ "$#" != 4 ] || [ "$1" != queue ] || [ "$2" != --thread ] || [ "$3" != 4b1c0de0-0000-4000-8000-000000000001 ]; then
  echo "wrong target" >> "$HOME/unexpected"; exit 97
fi
grep -q '"uncertain": true' "$HOME/.mesa/default/"*json || exit 99
printf '%s\n' "$4" >> "$HOME/native"
[ ! -f "$HOME/no-ack" ] || exit 1
echo "Queued message 01a2b46d-ae85-7c52-846f-bb27d4d069d0 for thread $3.""#);
    }

    pub fn managed_file(&self) -> PathBuf {
        self.root.join("managed/com.guillezorrilla.mesa.plist")
    }

    /// The Managed config the device management of the case's Mac delivers.
    pub fn managed(&self, settings: Value) {
        let file = self.managed_file();
        write(&file, &plist(&settings));
        chmod(&file, 0o644);
        chmod(file.parent().unwrap(), 0o755);
    }

    /// A file under the home.
    pub fn write(&self, path: &str, text: &str) {
        write(&self.home.join(path), text);
    }

    pub fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.home.join(path)).unwrap()
    }

    /// A session record `id` in the profile, a valid idle one on lantern-cove with `fields` over it.
    pub fn session(&self, id: &str, fields: Value) {
        let mut record = serde_json::json!({
            "id": id, "kind": "interactive", "project": "lantern-cove", "agent": "claude",
            "tmux": {"socket": "mesa", "session": "mesa", "window": format!("@{id}")},
            "startedAt": "2026-01-01T10:00:00.000Z",
            "lastState": {"state": "idle", "confidence": 1, "at": "2026-01-01T10:00:00.000Z", "source": "hook"},
            "events": [],
        });
        for (key, value) in fields.as_object().unwrap() {
            record[key] = value.clone();
        }
        self.write(
            &format!(".mesa/default/sessions/{id}.json"),
            &record.to_string(),
        );
    }

    /// The case's guarded tmux run on `args` in its folder, with the binary's environment.
    pub fn tmux(&self, args: &[&str]) -> std::process::Output {
        Command::new(self.bin.join("tmux"))
            .args(args)
            .current_dir(&self.cwd)
            .env_clear()
            .envs(self.env())
            .output()
            .unwrap()
    }

    /// A window alive in the default profile's server on the case's own tmux, running `command`
    /// and named by its own id, as a record's tmux target (session `mesa`) reads both; that id.
    pub fn window(&self, command: &str) -> String {
        let tmux = |args: &[&str]| {
            let mut all = vec!["-L", "mesa-default", "-f", "/dev/null"];
            all.extend_from_slice(args);
            let made = self.tmux(&all);
            assert!(made.status.success(), "{made:?}");
            String::from_utf8_lossy(&made.stdout).trim().to_owned()
        };
        let window = tmux(&[
            "new-session",
            "-d",
            "-s",
            "mesa",
            "-P",
            "-F",
            "#{window_id}",
            command,
        ]);
        tmux(&["rename-window", "-t", &window, &window]);
        window
    }

    /// A curl that reaches this Mac alone, and a Keychain of files, `keychain/<service>.<account>`.
    pub fn local_network(&self) {
        self.tool(
            "curl",
            "config=$(cat)\ncase \"$config\" in\n  'url = \"http://127.0.0.1:'*) printf '%s\\n' \"$config\" | /usr/bin/curl --noproxy '*' -K - ;;\n  *) echo 'fake curl: 127.0.0.1 only' >&2; exit 97 ;;\nesac\n",
        );
        self.tool(
            "osascript",
            "mkdir -p \"$HOME/keychain\"\nitem=\"$HOME/keychain/$6.$7\"\ncase \"$5\" in\n  set) cat > \"$item\"; echo 0 ;;\n  get) if [ -f \"$item\" ]; then printf '0 %s\\n' \"$(cat \"$item\")\"; else echo -25300; fi ;;\n  delete) if [ -f \"$item\" ]; then rm \"$item\"; echo 0; else echo -25300; fi ;;\nesac\n",
        );
    }

    /// A git command in `dir`, as the template's projects were made.
    pub fn git(&self, dir: &Path, args: &[&str]) {
        git(&self.home, dir, args);
    }
}

/// The time `hours` ago, or from now when negative.
pub fn ago(hours: i64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let at = now.unwrap().as_secs() as i64 - hours * 3_600;
    let (flag, at) = match cfg!(target_os = "macos") {
        true => ("-r", at.to_string()),
        false => ("-d", format!("@{at}")),
    };
    let args = ["-u", flag, &at, "+%Y-%m-%dT%H:%M:%S.000Z"];
    let date = std::process::Command::new("/bin/date").args(args).output();
    String::from_utf8(date.unwrap().stdout)
        .unwrap()
        .trim()
        .to_owned()
}

/// Every file of a home that holds `text`.
pub fn holding(home: &Path, text: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![home.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            match entry.file_type().unwrap() {
                kind if kind.is_dir() => folders.push(path),
                kind if kind.is_file() => {
                    let bytes = std::fs::read(&path).unwrap();
                    if String::from_utf8_lossy(&bytes).contains(text) {
                        found.push(path);
                    }
                }
                _ => {}
            }
        }
    }
    found
}

/// The message of a refusal.
pub fn message(said: &Value) -> &str {
    said["error"]["message"]
        .as_str()
        .unwrap_or_else(|| panic!("{said}"))
}

/// Waits for `done`, up to 20 seconds.
pub fn until(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed().as_secs() < 20, "no {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        stop_tmux(&self.bin, &self.tmux);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// `settings` as the property list a profile's payload becomes.
fn plist(settings: &Value) -> String {
    fn of(value: &Value) -> String {
        let text = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;");
        match value {
            Value::Bool(b) => format!("<{b}/>"),
            Value::Number(n) if n.is_f64() => format!("<real>{n}</real>"),
            Value::Number(n) => format!("<integer>{n}</integer>"),
            Value::String(s) => format!("<string>{}</string>", text(s)),
            Value::Array(all) => {
                format!("<array>{}</array>", all.iter().map(of).collect::<String>())
            }
            Value::Object(all) => {
                let one = |(key, value): (&String, &Value)| {
                    format!("<key>{}</key>{}", text(key), of(value))
                };
                format!("<dict>{}</dict>", all.iter().map(one).collect::<String>())
            }
            Value::Null => unreachable!("a property list has no null"),
        }
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\">{}</plist>",
        of(settings)
    )
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A short folder for this test process under /tmp, not TMPDIR, which on macOS is long enough to push
/// a host's or tmux's socket past the 104-byte limit; the folders of earlier test processes that
/// have ended go first.
fn base() -> &'static Path {
    static BASE: OnceLock<PathBuf> = OnceLock::new();
    BASE.get_or_init(|| {
        let temp = PathBuf::from("/tmp");
        for old in std::fs::read_dir(&temp).into_iter().flatten().flatten() {
            let name = old.file_name().to_string_lossy().into_owned();
            let Some(pid) = name.strip_prefix("mesa-app-") else {
                continue;
            };
            let alive = Command::new("/bin/kill")
                .args(["-0", pid])
                .stderr(Stdio::null())
                .status();
            if alive.is_ok_and(|s| !s.success()) {
                let _ = std::fs::remove_dir_all(old.path());
            }
        }
        let dir = temp.join(format!("mesa-app-{}", std::process::id()));
        emptied(&dir);
        dir.canonicalize().unwrap()
    })
}

/// `dir` made with nothing in it: macOS gives a process number again, and an earlier run may have left
/// its folder, with a library's read-only ones inside.
pub fn emptied(dir: &Path) {
    if dir.exists() {
        let _ = Command::new("/bin/chmod")
            .args(["-R", "u+w"])
            .arg(dir)
            .status();
        std::fs::remove_dir_all(dir).unwrap();
    }
    std::fs::create_dir_all(dir).unwrap();
}

/// What the recorder's fixture built once per job: `mesa init --vault` (the
/// profile and the vault as initProfile and initVault lay them out), `mesa register --create` of
/// two git projects, and the files its heredocs write. The files that name the home are per case.
fn template() -> &'static Path {
    static TEMPLATE: OnceLock<PathBuf> = OnceLock::new();
    TEMPLATE.get_or_init(|| {
        let home = base().join("template");
        let profile = home.join(".mesa/default");
        std::fs::create_dir_all(profile.join("sessions")).unwrap();
        for dir in [
            home.join(".mesa"),
            profile.clone(),
            profile.join("sessions"),
        ] {
            chmod(&dir, 0o700);
        }
        let vault = home.join("vault");
        // initVault's LAYOUT: log.md's first line marks a Mesa vault.
        let log = "- 2026-01-01T00:00:00.000Z vault initialised by mesa\n";
        write(&vault.join("log.md"), log);
        write(&vault.join("AGENTS.md"), VAULT_AGENTS);
        let index =
            "# Index\n\nOne line per note in `wiki/` and `projects/`: a link and a summary.\n";
        write(&vault.join("index.md"), index);
        for folder in ["raw", "wiki", "projects", "receipts", "daily"] {
            std::fs::create_dir_all(vault.join(folder)).unwrap();
        }
        for project in PROJECTS {
            let dir = home.join("code").join(project);
            std::fs::create_dir_all(&dir).unwrap();
            git(&home, &dir, &["init", "-q", "-b", "main"]);
            write(&dir.join("README.md"), &format!("# {project}\n"));
            git(&home, &dir, &["add", "README.md"]);
            let who = [
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.com",
            ];
            git(
                &home,
                &dir,
                &[&who[..], &["commit", "-qm", "init"]].concat(),
            );
            // minimalProject, written after the commit as register does.
            write(&dir.join("mesa.yaml"), &format!("name: {project}\n"));
        }
        write_tree(Path::new(HOME_FILES), &home);
        home
    })
}

/// `from`'s files written under `to`, at the same paths.
fn write_tree(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).unwrap().map(Result::unwrap) {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            write_tree(&path, &target);
        } else {
            write(&target, &std::fs::read_to_string(&path).unwrap());
        }
    }
}

/// The template's files that name the home: the profile's config and its registry.
fn lay_out_home(home: &Path) {
    let profile = home.join(".mesa/default");
    let vault = home.join("vault").display().to_string();
    write(
        &profile.join("config.yaml"),
        &CONFIG.replace("{vault}", &vault),
    );
    let mut registry = String::from(
        "# Projects registered with this profile. Managed by mesa register.\n\nprojects:\n",
    );
    for project in PROJECTS {
        let path = home.join("code").join(project);
        registry += &format!("  - name: {project}\n    path: {}\n", path.display());
    }
    write(&profile.join("registry.yaml"), &registry);
    // An author for what a case commits: a Mac makes one up from the account, Linux may not.
    write(
        &home.join(".gitconfig"),
        "[user]\n\tname = Mesa Test\n\temail = test@example.com\n",
    );
    for file in ["config.yaml", "registry.yaml"] {
        chmod(&profile.join(file), 0o600);
    }
}

fn fake_tools(bin: &Path, root: &Path) {
    let refuse = |tool: &str| format!("echo 'fake {tool}: refused in an app case' >&2\nexit 97\n");
    for tool in REFUSED {
        script(&bin.join(tool), &refuse(tool));
    }
    for (tool, answers) in SCRIPTED {
        script(&bin.join(tool), &format!("{answers}{}", refuse(tool)));
    }
    let tmux = match on_path("tmux") {
        None => "echo 'app case: no tmux on PATH' >&2\nexit 1\n".to_owned(),
        // rust's tmux-safe guard: this case's TMUX_TMPDIR only, and no -S outside the case.
        Some(real) => format!(
            "[ \"$TMUX_TMPDIR\" = '{tmp}' ] && [ -d \"$TMUX_TMPDIR\" ] || {{ echo 'app case tmux: refused, TMUX_TMPDIR is not the case' >&2; exit 1; }}\n\
             # The recorder's tmux was 3.8; doctor shows the version, so every host answers as it did.\n\
             [ \"$1\" = -V ] && {{ echo 'tmux 3.8'; exit 0; }}\n\
             prev=\n\
             for a in \"$@\"; do\n\
             \x20 case \"$prev\" in\n\
             \x20   -S) case \"$a\" in '{root}'/*) ;; *) echo 'app case tmux: refused, -S outside the case' >&2; exit 1 ;; esac; prev=; continue ;;\n\
             \x20   -L|-f|-c|-T) prev=; continue ;;\n\
             \x20 esac\n\
             \x20 case \"$a\" in\n\
             \x20   -S?*) echo 'app case tmux: refused, write -S <path> as two words' >&2; exit 1 ;;\n\
             \x20   -*) prev=$a ;;\n\
             \x20   *) break ;;\n\
             \x20 esac\n\
             done\n\
             unset TMUX TMUX_PANE\n\
             exec '{real}' \"$@\"\n",
            tmp = root.join("tmux").display(),
            root = root.display(),
            real = real.display(),
        ),
    };
    script(&bin.join("tmux"), &tmux);
    for path in READERS {
        let name = Path::new(path).file_name().unwrap();
        std::os::unix::fs::symlink(path, bin.join(name)).unwrap();
    }
    if let Some(git) = on_path("git") {
        std::os::unix::fs::symlink(git, bin.join("git")).unwrap();
    }
}

/// A tool on the test's own PATH (not the case's): git and tmux.
fn on_path(tool: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(tool))
        .find(|p| p.is_file())
}

type Ran = (Option<i32>, Vec<u8>, Vec<u8>);

fn run(args: &[&str], stdin: &[u8], cwd: &Path, env: &[(&str, std::ffi::OsString)]) -> Ran {
    use std::io::{Read, Write};
    use std::os::unix::process::CommandExt;
    let mut command = Command::new(env!("CARGO_BIN_EXE_mesa"));
    command
        .args(args)
        .current_dir(cwd)
        .env_clear()
        .envs(env.iter().map(|(k, v)| (k, v)));
    // Anything that still reaches for the network meets a port nothing listens on.
    for proxy in [
        "HTTPS_PROXY",
        "HTTP_PROXY",
        "ALL_PROXY",
        "https_proxy",
        "http_proxy",
    ] {
        command.env(proxy, "http://127.0.0.1:9");
    }
    // /usr/bin/git is xcrun's shim: it needs the developer folder the test was given.
    if let Some(dir) = std::env::var_os("DEVELOPER_DIR") {
        command.env("DEVELOPER_DIR", dir);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    let input = stdin.to_vec();
    let writer = std::thread::spawn(move || {
        let _ = pipe.write_all(&input);
    });
    fn drain(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            bytes
        })
    }
    let out = drain(child.stdout.take().unwrap());
    let err = drain(child.stderr.take().unwrap());
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status.code();
        }
        if start.elapsed() > TIMEOUT {
            let group = format!("-{}", child.id());
            let _ = Command::new("/bin/kill")
                .args(["-KILL", "--", &group])
                .status();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let _ = writer.join();
    (status, out.join().unwrap(), err.join().unwrap())
}

/// Ends the tmux servers a case started, each by its socket in the case's folder.
fn stop_tmux(bin: &Path, tmux: &Path) {
    for dir in std::fs::read_dir(tmux).into_iter().flatten().flatten() {
        for socket in std::fs::read_dir(dir.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            let _ = Command::new(bin.join("tmux"))
                .env_clear()
                .env("TMUX_TMPDIR", tmux)
                .arg("-S")
                .arg(socket.path())
                .arg("kill-server")
                .stderr(Stdio::null())
                .status();
        }
    }
}

/// rust-anything's redact_cwd: the case's folder, its real path first, as [CWD].
fn redact_cwd(text: &str, cwd: &Path) -> String {
    let real = cwd.canonicalize().unwrap_or_else(|_| cwd.to_owned());
    text.replace(&*real.to_string_lossy(), "[CWD]")
        .replace(&*cwd.to_string_lossy(), "[CWD]")
}

/// This home written as the recorder's, so the `home` normalizer folds it as it folded that one.
fn home_as_recorded(text: &str, home: &Path) -> String {
    text.replace(&*home.to_string_lossy(), &recording().home)
}

/// What the recording says: the recorder's home, the normalizers in the order rust-anything
/// applies them (cases/recording.json), and each case's wild fields (cases/wild.json).
struct Recording {
    home: String,
    normalizers: Vec<Regex>,
    wild: BTreeMap<String, Vec<String>>,
}

fn recording() -> &'static Recording {
    static RECORDING: OnceLock<Recording> = OnceLock::new();
    RECORDING.get_or_init(|| {
        let read = |file: &str| -> Value {
            let text = std::fs::read_to_string(Path::new(CASES).join(file)).unwrap();
            serde_json::from_str(&text).unwrap()
        };
        let config = read("recording.json");
        let mut patterns: Vec<&str> = config["normalize"]
            .as_array()
            .unwrap()
            .iter()
            .map(|name| match name.as_str().unwrap() {
                "timestamps" => TIMESTAMP,
                "uuids" => UUID,
                other => panic!("normalizer {other} is not one rust-anything has"),
            })
            .collect();
        let named = config["normalizers"].as_object().unwrap();
        patterns.extend(named.values().map(|p| p.as_str().unwrap()));
        let words = |v: &Value| {
            v.as_array()
                .unwrap()
                .iter()
                .map(|f| f.as_str().unwrap().to_owned())
                .collect()
        };
        let cases = read("wild.json");
        Recording {
            home: named["home"].as_str().unwrap().to_owned(),
            normalizers: patterns
                .into_iter()
                .map(|p| Regex::new(p).unwrap())
                .collect(),
            wild: cases["cases"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(name, entry)| (name.clone(), words(&entry["wild"])))
                .collect(),
        }
    })
}

/// A case the recording has no entry for reads its wildcards everywhere (rust-anything's wild_in).
fn wild_fields(name: &str) -> Vec<String> {
    let every = || ["stdout", "stderr"].map(str::to_owned).to_vec();
    recording().wild.get(name).cloned().unwrap_or_else(every)
}

fn normalize(text: &str) -> String {
    let fold = |text: String, re: &Regex| re.replace_all(&text, "[..]").into_owned();
    recording().normalizers.iter().fold(text.to_owned(), fold)
}

/// rust-anything's compare_with: None when the two match, else the first line where they part.
fn differs(expected: &str, actual: &str, wild: bool) -> Option<String> {
    let (e, a) = (normalize(expected), normalize(actual));
    if if wild { text_matches(&e, &a) } else { e == a } {
        return None;
    }
    let (el, al): (Vec<&str>, Vec<&str>) = (e.lines().collect(), a.lines().collect());
    let same = |x: &str, y: &str| if wild { line_matches(x, y) } else { x == y };
    let at = el.iter().zip(&al).position(|(x, y)| !same(x, y));
    let at = at.unwrap_or(el.len().min(al.len()));
    let (x, y) = (
        el.get(at).unwrap_or(&"(none)"),
        al.get(at).unwrap_or(&"(none)"),
    );
    // A long JSON line is shown from a little before where the two part.
    let col = x.chars().zip(y.chars()).take_while(|(p, q)| p == q).count();
    let col = col.saturating_sub(80);
    let cut = |s: &str| s.chars().skip(col).take(300).collect::<String>();
    Some(format!(
        "line {}, from column {}\n  expected: {}\n  got:      {}",
        at + 1,
        col + 1,
        cut(x),
        cut(y)
    ))
}

/// trycmd's matching: `[..]` is any text within a line, a `...` line any number of lines.
fn text_matches(expected: &str, actual: &str) -> bool {
    if expected.ends_with('\n') != actual.ends_with('\n') {
        return false;
    }
    let lines = |t: &str| -> Vec<String> {
        match t.strip_suffix('\n').unwrap_or(t) {
            "" if t.is_empty() => Vec::new(),
            body => body.split('\n').map(str::to_owned).collect(),
        }
    };
    let (e, a) = (lines(expected), lines(actual));
    let m = a.len();
    let mut next = vec![false; m + 1];
    next[m] = true;
    for line in e.iter().rev() {
        let mut cur = vec![false; m + 1];
        for j in (0..=m).rev() {
            cur[j] = if line == "..." {
                next[j] || (j < m && cur[j + 1])
            } else {
                j < m && line_matches(line, &a[j]) && next[j + 1]
            };
        }
        next = cur;
    }
    next[0]
}

fn line_matches(expected: &str, actual: &str) -> bool {
    let parts: Vec<&str> = expected.split("[..]").collect();
    let [first, .., last] = parts[..] else {
        return expected == actual;
    };
    let Some(mut rest) = actual
        .strip_prefix(first)
        .and_then(|r| r.strip_suffix(last))
    else {
        return false;
    };
    for mid in &parts[1..parts.len() - 1] {
        match rest.find(mid) {
            Some(i) => rest = &rest[i + mid.len()..],
            None => return false,
        }
    }
    true
}

/// The written file an expected one is: the same path, else the first unpaired one whose path
/// differs only where a normalizer matches (a file named by a time or an id).
fn pair(path: &Path, written: &BTreeMap<PathBuf, Vec<u8>>, paired: &[PathBuf]) -> Option<PathBuf> {
    if written.contains_key(path) {
        return Some(path.to_owned());
    }
    let shape = |p: &Path| normalize(&p.to_string_lossy());
    written
        .keys()
        .find(|p| !paired.contains(p) && shape(p) == shape(path))
        .cloned()
}

/// Every file under `root`, by its path from there.
pub fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => stack.push(path),
                Ok(kind) if kind.is_file() => {
                    let bytes = std::fs::read(&path).unwrap_or_default();
                    found.insert(path.strip_prefix(root).unwrap().to_owned(), bytes);
                }
                _ => {}
            }
        }
    }
    found
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    std::fs::set_permissions(to, std::fs::metadata(from).unwrap().permissions()).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else if let Err(e) = std::fs::copy(entry.path(), &target) {
            // A file git's background housekeeping removed after read_dir listed it (seen once on
            // CI) is not part of the home; anything else is still an error.
            assert_eq!(
                e.kind(),
                std::io::ErrorKind::NotFound,
                "copy {}: {e}",
                entry.path().display()
            );
            assert!(
                target.parent().is_some_and(Path::exists),
                "copy {}: {e}",
                entry.path().display()
            );
        }
    }
}

fn git(home: &Path, dir: &Path, args: &[&str]) {
    let mut command = Command::new(on_path("git").expect("app cases need git on PATH"));
    command
        .args(args)
        .current_dir(dir)
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        // No background gc or maintenance that changes the template while cases copy it.
        .env("GIT_CONFIG_COUNT", "2")
        .env("GIT_CONFIG_KEY_0", "gc.auto")
        .env("GIT_CONFIG_VALUE_0", "0")
        .env("GIT_CONFIG_KEY_1", "maintenance.auto")
        .env("GIT_CONFIG_VALUE_1", "false")
        // Fixed dates make the projects' commits, and so their hashes, the recorder's.
        .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z");
    if let Some(developer) = std::env::var_os("DEVELOPER_DIR") {
        command.env("DEVELOPER_DIR", developer);
    }
    assert!(
        command.status().unwrap().success(),
        "git {args:?} failed in {}",
        dir.display()
    );
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A program at `path` that runs `body`, kept beside it as `<path>.sh`. The program is a link to one
/// starter for the whole test process: macOS checks a file the first time it runs, which takes
/// longer than most of what a case runs. Replace one with `Live::tool`: to write into it changes all.
fn script(path: &Path, body: &str) {
    static STARTER: OnceLock<PathBuf> = OnceLock::new();
    let starter = STARTER.get_or_init(|| {
        let file = base().join("starter");
        programs(&[(file.clone(), "#!/bin/sh\n. \"$0.sh\"\n".to_owned())]);
        file
    });
    let kept = script_body(path);
    for old in [path, &kept] {
        let _ = std::fs::remove_file(old);
    }
    std::fs::write(kept, body).unwrap();
    std::fs::hard_link(starter, path).unwrap();
}

/// Where the program `script` made at `path` keeps what it runs.
pub fn script_body(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.sh", path.display()))
}

/// Each file written with its text, to be run. A shell writes them: a child that another test's
/// thread starts would inherit this process's open file, and Linux runs no file that is still open
/// for writing ("Text file busy").
fn programs(files: &[(PathBuf, String)]) {
    let each = "while [ $# -gt 0 ]; do printf %s \"$2\" > \"$1\" && chmod 755 \"$1\" || exit 1; shift 2; done";
    let mut shell = Command::new("/bin/sh");
    shell.args(["-c", each, "sh"]);
    for (path, text) in files {
        shell.arg(path).arg(text);
    }
    assert!(shell.status().unwrap().success(), "{files:?}");
}

pub fn chmod(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}
