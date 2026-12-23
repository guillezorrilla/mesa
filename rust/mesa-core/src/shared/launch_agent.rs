//! packages/core/src/lib/launch-agent.ts `launchAgent`, and phone/listener.ts `phoneListener` over
//! it: this profile's logged-in GUI LaunchAgent, through /usr/bin/id and /bin/launchctl. A run
//! that does not start reads as one that failed, as execFile's does.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::process::Ran;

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

/// One of Mesa's LaunchAgents: `AgentSpec` with the profile's paths.
pub struct Agent {
    label: String,
    plist: PathBuf,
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

/// `ctx.run` for launchd's tools: a run that does not start is `ok: false`.
fn run(program: &str, args: &[&str]) -> Ran {
    crate::shared::process::run(program, args, 5).unwrap_or(Ran {
        ok: false,
        stdout: String::new(),
        stderr: String::new(),
        failed: String::new(),
    })
}

fn xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn string(value: &str) -> String {
    format!("<string>{}</string>", xml(value))
}

/// `/^\s*pid = (\d+)$/m`'s number.
fn pid_in(text: &str) -> Option<f64> {
    text.split(['\n', '\r', '\u{2028}', '\u{2029}'])
        .find_map(|line| {
            let digits = line
                .trim_start_matches(crate::shared::formats::schema::is_js_space)
                .strip_prefix("pid = ")?;
            (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
                .then(|| crate::shared::formats::js_json::number_of(digits))
        })
}

/// A look's `{ label, plist, loaded, pid? }`.
pub struct Status {
    pub loaded: bool,
    pub pid: Option<f64>,
}

/// `launchAgent`'s label and plist: `com.mesa.<name>.<profile>` in ~/Library/LaunchAgents.
pub fn place(call: &Call, name: &str) -> Option<(String, PathBuf)> {
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let label = format!("com.mesa.{name}.{}", crate::profile::context::current(call));
    let plist = Path::new(&home)
        .join("Library/LaunchAgents")
        .join(format!("{label}.plist"));
    Some((label, plist))
}

impl Agent {
    /// The phone listener's agent (`phoneListener`): `mesa phone serve`, kept alive.
    pub fn phone(call: &Call) -> Option<Agent> {
        let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
        let profile = crate::profile::context::current(call);
        let (label, plist) = place(call, "phone")?;
        Some(Agent {
            label,
            plist,
            root: crate::profile::context::path_of(call, "root"),
            home,
            profile,
            command: &["phone", "serve"],
            log: "phone",
            what: "phone listener",
            every: None,
        })
    }

    /// The Slack listener's agent: `mesa slack serve`, kept alive until it ends by itself.
    pub fn slack(call: &Call) -> Option<Agent> {
        let (label, plist) = place(call, "slack")?;
        Some(Agent {
            label,
            plist,
            command: &["slack", "serve"],
            log: "slack",
            what: "Slack listener",
            ..Agent::phone(call)?
        })
    }

    /// The profile's scheduler (automations/launchd.ts): `automations tick` every 30 seconds.
    pub fn scheduler(call: &Call) -> Option<Agent> {
        let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
        let (label, plist) = place(call, "automations")?;
        Some(Agent {
            label,
            plist,
            root: crate::profile::context::path_of(call, "root"),
            home,
            profile: crate::profile::context::current(call),
            command: &["automations", "tick"],
            log: "automation",
            what: "scheduler",
            every: Some(30),
        })
    }

    /// The look `status` answers: `{ label, plist, loaded, pid? }`.
    pub fn look(&self, found: &Status) -> Option<Value> {
        let mut out =
            json!({"label": self.label, "plist": self.plist.to_str()?, "loaded": found.loaded});
        if let Some(pid) = found.pid {
            out["pid"] = crate::shared::formats::js_json::number(pid);
        }
        Some(out)
    }

    fn domain(&self) -> Result<String, Threw> {
        let uid = run("/usr/bin/id", &["-u"]);
        let id = crate::shared::formats::schema::js_trim(&uid.stdout);
        if !uid.ok || id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Threw::internal(
                "cannot resolve the logged-in user for launchd",
            ));
        }
        Ok(format!("gui/{id}"))
    }

    pub fn exists(&self) -> bool {
        self.plist.exists()
    }

    pub fn status(&self) -> Result<Status, Threw> {
        if !self.exists() {
            return Ok(Status {
                loaded: false,
                pid: None,
            });
        }
        let target = format!("{}/{}", self.domain()?, self.label);
        let result = run("/bin/launchctl", &["print", &target]);
        let pid = if result.ok {
            pid_in(&result.stdout)
        } else {
            None
        };
        Ok(Status {
            loaded: result.ok,
            pid,
        })
    }

    /// The plist's ProgramArguments: this Mesa CLI's (`MesaDeps.self`), then the subcommand.
    fn program_arguments(&self, me: &[String]) -> String {
        let words = me
            .iter()
            .map(String::as_str)
            .chain(["--profile", &self.profile, "--json"])
            .chain(self.command.iter().copied());
        let strings: String = words.map(string).collect();
        format!("<key>ProgramArguments</key><array>{strings}</array>")
    }

    fn runs_this_cli(&self, me: &[String]) -> bool {
        std::fs::read(&self.plist)
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .is_some_and(|text| text.contains(&self.program_arguments(me)))
    }

    fn start(&self) -> Result<Status, Threw> {
        let user = self.domain()?;
        if !self.status()?.loaded {
            run(
                "/bin/launchctl",
                &["bootstrap", &user, self.plist.to_str().unwrap_or_default()],
            );
        }
        run(
            "/bin/launchctl",
            &["kickstart", &format!("{user}/{}", self.label)],
        );
        self.status()
    }

    fn restart(&self) -> Result<(), Threw> {
        let target = format!("{}/{}", self.domain()?, self.label);
        run("/bin/launchctl", &["kickstart", "-k", &target]);
        Ok(())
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
        if self.exists() && self.status().is_ok_and(|s| s.pid.is_some_and(|p| p != 0.0)) {
            self.ensure(me);
        }
    }

    /// `install`; `None` when this Mesa CLI's words are unknown, which the original knows.
    pub fn install(&self, me: Option<&[String]>) -> Step<Status> {
        if self.exists() {
            let plist = self.plist.to_str()?;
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
        let mut env = vec![
            ("HOME", self.home.clone()),
            ("LANG", "en_US.UTF-8".into()),
            ("LC_CTYPE", "en_US.UTF-8".into()),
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
        let vars: String = env
            .iter()
            .map(|(k, v)| format!("<key>{}</key>{}", xml(k), string(v)))
            .collect();
        let log = |stream: &str| format!("{}/{}-{stream}.log", self.root, self.log);
        let fields = [
            format!("<key>Label</key>{}", string(&self.label)),
            self.program_arguments(me),
            format!("<key>WorkingDirectory</key>{}", string(&self.root)),
            format!("<key>EnvironmentVariables</key><dict>{vars}</dict>"),
            match self.every {
                None => "<key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict><key>RunAtLoad</key><true/>".into(),
                Some(every) => format!("<key>StartInterval</key><integer>{every}</integer><key>RunAtLoad</key><true/>"),
            },
            format!("<key>StandardOutPath</key>{}", string(&log("stdout"))),
            format!("<key>StandardErrorPath</key>{}", string(&log("stderr"))),
        ];
        if let Err(e) = std::fs::create_dir_all(self.plist.parent()?) {
            return Some(Err(Threw::internal(e.to_string())));
        }
        let user = match self.domain() {
            Ok(user) => user,
            Err(threw) => return Some(Err(threw)),
        };
        let text = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>{}</dict></plist>\n",
            fields.concat()
        );
        crate::shared::state::write_atomic(&self.plist, text.as_bytes(), 0o600)?;
        let plist = self.plist.to_str()?;
        if let Err(detail) =
            crate::shared::process::exec("/bin/launchctl", &["bootstrap", &user, plist], 5, None)?
        {
            let _ = std::fs::remove_file(&self.plist);
            let message = format!("cannot install {}: {detail}", self.what);
            return Some(Err(Threw::internal(message)));
        }
        Some(self.status())
    }

    /// `uninstall`: launchd lets it go, then the plist goes.
    pub fn uninstall(&self) -> Result<(), Threw> {
        let target = format!("{}/{}", self.domain()?, self.label);
        // A run this process cannot wait on reads as one that failed with no detail.
        let ran = crate::shared::process::exec("/bin/launchctl", &["bootout", &target], 5, None)
            .unwrap_or_else(|| Err(String::new()));
        if let Err(detail) = ran
            && self.status()?.loaded
        {
            return Err(Threw::internal(format!(
                "cannot unload {}: {detail}",
                self.what
            )));
        }
        let _ = std::fs::remove_file(&self.plist);
        Ok(())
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
        let ours = crate::cli::table::table().version.as_str();
        if self.version_of(found.pid).as_deref() == Some(ours) || !self.runs_this_cli(me?) {
            return Some(self.fields(&found));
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
