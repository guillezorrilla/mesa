//! Mesa's services, which run with nobody at the terminal: the scheduler, the phone listener and the
//! Slack listener, each once a profile. They are LaunchAgents on a Mac (launchd.rs) and units of the
//! person's own systemd on Linux (systemd.rs, ADR-0049); callers do not learn which. A run that does not
//! start reads as one that failed, as execFile's does.

mod launchd;
mod systemd;

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::process::Ran;
use crate::shared::system::{self, System};

pub use systemd::{renew_listeners, run_apart, unattended};

/// What a failed look or change throws (core's MesaError code and message), which the phone
/// listener's callers catch and the scheduler's print.
pub struct Threw(pub &'static str, pub String);

impl Threw {
    fn internal(message: impl Into<String>) -> Self {
        Threw("internal", message.into())
    }
    fn usage(message: impl Into<String>) -> Self {
        Threw("usage", message.into())
    }
}

impl From<Threw> for Failure {
    fn from(Threw(code, message): Threw) -> Failure {
        Failure::new(code, message)
    }
}

type Step<T> = Option<Result<T, Threw>>;

/// What a service finds in its environment.
type Env = [(&'static str, String)];

/// One of Mesa's services: `AgentSpec` with the profile's paths.
pub struct Agent {
    label: String,
    /// Its plist or unit, which is there while it is installed.
    file: PathBuf,
    root: String,
    home: String,
    profile: String,
    /// `spec.command`, `spec.log`, `spec.what`, and `spec.run`: every so many seconds, or
    /// kept alive (`None`).
    command: &'static [&'static str],
    log: &'static str,
    what: &'static str,
    every: Option<u32>,
}

/// `ctx.run` for the system's tools: a run that does not start is `ok: false`.
fn run(program: &str, args: &[&str]) -> Ran {
    crate::shared::process::run(program, args, 5).unwrap_or(Ran {
        ok: false,
        code: None,
        stdout: String::new(),
        stderr: String::new(),
        failed: String::new(),
    })
}

/// A look's `{ label, plist, loaded, pid? }`.
pub struct Status {
    pub loaded: bool,
    pub pid: Option<f64>,
}

/// The services a profile can have, by name.
const SCHEDULER: &str = "automations";
const PHONE: &str = "phone";
const SLACK: &str = "slack";
const LISTENERS: [&str; 2] = [PHONE, SLACK];
/// The unit that opens a restart's sessions again (systemd.rs).
pub const RESUME: &str = "resume";

fn label(name: &str, profile: &str) -> String {
    format!("com.mesa.{name}.{profile}")
}

fn file(home: &str, label: &str) -> PathBuf {
    let file = match system::here() {
        System::Mac => launchd::file(label),
        System::Linux => systemd::file(label),
    };
    Path::new(home).join(file)
}

/// Whether `profile` has its service `name` installed.
pub fn installed(home: &str, name: &str, profile: &str) -> bool {
    file(home, &label(name, profile)).exists()
}

impl Agent {
    fn new(
        call: &Call,
        name: &str,
        command: &'static [&'static str],
        log: &'static str,
        what: &'static str,
        every: Option<u32>,
    ) -> Option<Agent> {
        let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
        let profile = crate::profile::context::current(call);
        let label = label(name, &profile);
        Some(Agent {
            file: file(&home, &label),
            label,
            root: crate::profile::context::path_of(call, "root"),
            home,
            profile,
            command,
            log,
            what,
            every,
        })
    }

    /// The phone listener's agent (`phoneListener`): `mesa phone serve`, kept alive.
    pub fn phone(call: &Call) -> Option<Agent> {
        let command = &["phone", "serve"];
        Agent::new(call, PHONE, command, "phone", "phone listener", None)
    }

    /// The Slack listener's agent: `mesa slack serve`, kept alive until it ends by itself.
    pub fn slack(call: &Call) -> Option<Agent> {
        let command = &["slack", "serve"];
        Agent::new(call, SLACK, command, "slack", "Slack listener", None)
    }

    /// The profile's scheduler (automations/launchd.ts): `automations tick` every 30 seconds.
    pub fn scheduler(call: &Call) -> Option<Agent> {
        let command = &["automations", "tick"];
        Agent::new(
            call,
            SCHEDULER,
            command,
            "automation",
            "scheduler",
            Some(30),
        )
    }

    /// The look `status` answers: `{ label, plist, loaded, pid? }`.
    pub fn look(&self, found: &Status) -> Option<Value> {
        let mut out =
            json!({"label": self.label, "plist": self.file.to_str()?, "loaded": found.loaded});
        if let Some(pid) = found.pid {
            out["pid"] = crate::shared::formats::js_json::number(pid);
        }
        Some(out)
    }

    pub fn exists(&self) -> bool {
        self.file.exists()
    }

    pub fn status(&self) -> Result<Status, Threw> {
        match system::here() {
            System::Mac => launchd::status(self),
            System::Linux => systemd::status(self),
        }
    }

    fn start(&self) -> Result<Status, Threw> {
        match system::here() {
            System::Mac => launchd::start(self),
            System::Linux => systemd::start(self),
        }
    }

    fn restart(&self) -> Result<(), Threw> {
        match system::here() {
            System::Mac => launchd::restart(self),
            System::Linux => systemd::restart(self),
        }
    }

    /// `uninstall`: the system lets it go, then its file goes.
    pub fn uninstall(&self) -> Result<(), Threw> {
        match system::here() {
            System::Mac => launchd::uninstall(self),
            System::Linux => systemd::uninstall(self),
        }
    }

    /// What it runs: this Mesa CLI (`MesaDeps.self`), then the subcommand.
    fn words<'a>(&'a self, me: &'a [String]) -> Vec<&'a str> {
        let me = me.iter().map(String::as_str);
        me.chain(["--profile", &self.profile, "--json"])
            .chain(self.command.iter().copied())
            .collect()
    }

    fn runs_this_cli(&self, me: &[String]) -> bool {
        std::fs::read(&self.file)
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .is_some_and(|text| {
                text.contains(&match system::here() {
                    System::Mac => launchd::program(self, me),
                    System::Linux => systemd::program(self.words(me)),
                })
            })
    }

    /// The agent run from the start, so it reads what changed: installed when it is not.
    pub fn renew(&self, me: Option<&[String]>) -> Step<Status> {
        if !self.exists() {
            return self.install(me);
        }
        let renewed = self.status().and_then(|found| match found.loaded {
            true => self.restart().and_then(|()| self.status()),
            false => self.start(),
        });
        Some(renewed)
    }

    /// A running agent of another version restarted onto this one; one that ended stays ended.
    pub fn update(&self, me: Option<&[String]>) {
        if !self.exists() {
            return;
        }
        // Startup and a concurrent status check must not both restart the same listener.
        let lock = Path::new(&self.root).join(format!("{}-update.lock", self.log));
        let Some(Ok(_guard)) = crate::shared::state::Lock::wait(&lock, 0, 0) else {
            return;
        };
        if let Ok(found) = self.status()
            && self.version_of(found.pid).is_some()
        {
            self.refresh(&found, me);
        }
    }

    /// `install`; `None` when this Mesa CLI's words are unknown, which the original knows.
    pub fn install(&self, me: Option<&[String]>) -> Step<Status> {
        if self.exists() {
            let plist = self.file.to_str()?;
            let message = format!(
                "{plist} already exists and is not owned by this {}",
                self.what
            );
            return Some(Err(Threw::usage(message)));
        }
        let me = me?;
        if me
            .first()
            .is_none_or(|first| !Path::new(first).is_absolute())
        {
            let message = format!("{} needs an absolute Mesa CLI executable", self.what);
            return Some(Err(Threw::usage(message)));
        }
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let path = std::env::var("PATH").unwrap_or_else(|_| {
            "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin".into()
        });
        // The one every Linux has.
        let locale = match system::here() {
            System::Mac => "en_US.UTF-8",
            System::Linux => "C.UTF-8",
        };
        let mut env = vec![
            ("HOME", self.home.clone()),
            ("LANG", locale.into()),
            ("LC_CTYPE", locale.into()),
            ("PATH", path),
            ("MESA_SESSION_ID", String::new()),
        ];
        if let Some(broker) = crate::sources::fetch::own_broker() {
            env.push(("MESA_BROKER_URL", broker));
        }
        if let Some(helper) = var("MESA_NOTIFICATION_HELPER") {
            if !Path::new(&helper).is_absolute() {
                return Some(Err(Threw::usage(
                    "MESA_NOTIFICATION_HELPER must be an absolute bundled Mesa executable",
                )));
            }
            env.push(("MESA_NOTIFICATION_HELPER", helper));
        }
        match system::here() {
            System::Mac => launchd::install(self, me, &env),
            System::Linux => Some(systemd::install(self, me, &env)),
        }
    }

    /// The version the listener running as `pid` recorded in `<log>-listener.json`.
    fn version_of(&self, pid: Option<f64>) -> Option<String> {
        let pid = pid.filter(|p| *p != 0.0)?;
        let text = std::fs::read(Path::new(&self.root).join(format!("{}-listener.json", self.log)))
            .ok()?;
        let record = crate::shared::formats::js_json::parse(std::str::from_utf8(&text).ok()?)??;
        (record.get("pid").and_then(Value::as_f64) == Some(pid))
            .then(|| record.get("version")?.as_str().map(str::to_owned))?
    }

    /// `state` as `ensureListener` shows it: listening, and the version a listener runs.
    fn fields(&self, found: &Status) -> Value {
        let mut out = json!({"listening": found.loaded});
        if let Some(version) = self.version_of(found.pid) {
            let outdated = version != crate::cli::table::table().version;
            out["listenerVersion"] = json!(version);
            if outdated {
                out["listenerOutdated"] = json!(true);
            }
        }
        out
    }

    /// `ensureListener`: installs, starts, or restarts onto this version the listener, as
    /// status fields; not listening when it cannot run. `None` where only the original knows
    /// this Mesa CLI's words.
    pub fn ensure(&self, me: Option<&[String]>) -> Option<Value> {
        let not = || json!({"listening": false});
        if !self.exists() {
            return Some(match self.install(me)? {
                Ok(found) => self.fields(&found),
                Err(_) => not(),
            });
        }
        let Ok(found) = self.status() else {
            return Some(not());
        };
        if found.pid.is_none_or(|p| p == 0.0) {
            return Some(self.start().map_or_else(|_| not(), |s| self.fields(&s)));
        }
        self.refresh(&found, me)
    }

    fn refresh(&self, found: &Status, me: Option<&[String]>) -> Option<Value> {
        let not = || json!({"listening": false});
        let ours = crate::cli::table::table().version.as_str();
        if self.version_of(found.pid).as_deref() == Some(ours) || !self.runs_this_cli(me?) {
            return Some(self.fields(found));
        }
        if self.restart().is_err() {
            return Some(not());
        }
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let Ok(now) = self.status() else {
                return Some(not());
            };
            if now.pid.is_some_and(|p| p != 0.0)
                && self.version_of(now.pid).as_deref() == Some(ours)
            {
                return Some(self.fields(&now));
            }
        }
        Some(self.status().map_or_else(|_| not(), |s| self.fields(&s)))
    }
}
