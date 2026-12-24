//! The services on Linux: units of the person's own systemd (ADR-0049), through systemctl --user. Their
//! systemd runs while the person is signed in, and all the time once lingering is on, which only an
//! administrator turns on: Mesa says how and never does it.
//!
//! `KillMode=process`: what a service started, as a worker or an agent, is not the service's to end.

use std::path::{Path, PathBuf};

use super::{Agent, Env, Status, Threw};
use crate::shared::process::Ran;
use crate::shared::system;

const SYSTEMCTL: &str = "/usr/bin/systemctl";
const LOGINCTL: &str = "/usr/bin/loginctl";
const SYSTEMD_RUN: &str = "/usr/bin/systemd-run";

/// Where the person's units are, under the home.
const UNITS: &str = ".config/systemd/user";

/// A service's file under the home.
pub(super) fn file(label: &str) -> String {
    format!("{UNITS}/{label}.service")
}

/// `program` with the way to the person's systemd, which a session that no login made does not know.
fn run(program: &str, args: &[&str]) -> Ran {
    // SAFETY: geteuid takes nothing and cannot fail.
    let own = format!("/run/user/{}", unsafe { libc::geteuid() });
    let known = std::env::var("XDG_RUNTIME_DIR").ok();
    let place = known.filter(|dir| !dir.is_empty()).unwrap_or(own);
    let env = [("XDG_RUNTIME_DIR", place.as_str())];
    let ran = crate::shared::process::run_input_env(program, args, 15, b"", &env);
    ran.unwrap_or_else(|| Ran {
        ok: false,
        code: None,
        stdout: String::new(),
        stderr: format!("{program} did not run"),
        failed: String::new(),
    })
}

fn systemctl(args: &[&str]) -> Result<String, String> {
    let ran = run(SYSTEMCTL, &[&["--user"], args].concat());
    match ran.ok {
        true => Ok(ran.stdout),
        false => Err(ran.detail().unwrap_or_default().to_owned()),
    }
}

impl Agent {
    /// The unit that is started: the timer of one that runs every so often.
    fn unit(&self) -> String {
        match self.every {
            Some(_) => format!("{}.timer", self.label),
            None => format!("{}.service", self.label),
        }
    }

    fn timer(&self) -> PathBuf {
        self.file.with_extension("timer")
    }
}

pub(super) fn status(agent: &Agent) -> Result<Status, Threw> {
    let none = Status {
        loaded: false,
        pid: None,
    };
    if !agent.exists() {
        return Ok(none);
    }
    let args = ["show", "-p", "ActiveState", "-p", "MainPID", &agent.unit()];
    let Ok(shown) = systemctl(&args) else {
        return Ok(none);
    };
    let field = |name: &str| {
        let line = shown.lines().find_map(|line| line.strip_prefix(name));
        line.and_then(|line| line.strip_prefix('='))
    };
    let state = field("ActiveState").unwrap_or_default();
    let pid = field("MainPID").and_then(|pid| pid.parse().ok());
    Ok(Status {
        loaded: ["active", "activating", "reloading"].contains(&state),
        pid: pid.filter(|pid| *pid != 0.0),
    })
}

pub(super) fn start(agent: &Agent) -> Result<Status, Threw> {
    let _ = systemctl(&["start", &agent.unit()]);
    status(agent)
}

pub(super) fn restart(agent: &Agent) -> Result<(), Threw> {
    let _ = systemctl(&["restart", &agent.unit()]);
    Ok(())
}

/// `text` where a unit's line would read `%h` as something else.
fn plain(text: &str) -> String {
    text.replace('%', "%%")
}

/// `text` as one word of a unit's line.
fn quoted(text: &str) -> String {
    format!(
        "\"{}\"",
        plain(text).replace('\\', "\\\\").replace('"', "\\\"")
    )
}

/// The line that runs `words`; the `:` has a `$` in them mean itself.
pub(super) fn program(words: Vec<&str>) -> String {
    let words: Vec<String> = words.into_iter().map(quoted).collect();
    format!("ExecStart={}", words.join(" ").replacen('"', "\":", 1))
}

/// A unit that runs `words` as `agent` would, `how` being its other lines.
fn service(agent: &Agent, words: Vec<&str>, env: &Env, log: &str, how: &str) -> String {
    let env = env
        .iter()
        .map(|(key, value)| quoted(&format!("{key}={value}")));
    let env: String = env.map(|pair| format!("Environment={pair}\n")).collect();
    let root = plain(&agent.root);
    format!(
        "[Service]\n{}\nWorkingDirectory={root}\n{env}StandardOutput=append:{root}/{log}-stdout.log\nStandardError=append:{root}/{log}-stderr.log\nKillMode=process\n{how}",
        program(words)
    )
}

const AT_START: &str = "\n[Install]\nWantedBy=default.target\n";

/// The unit that opens again, once the machine has started, the sessions its restart ended: there
/// while the profile has any service.
fn resume(agent: &Agent) -> (String, PathBuf) {
    let label = super::label(super::RESUME, &agent.profile);
    let file = super::file(&agent.home, &label);
    (format!("{label}.service"), file)
}

fn write(file: &Path, text: &str) -> Result<(), String> {
    let folder = file.parent().ok_or("no folder for the unit")?;
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let written = crate::shared::state::write_atomic(file, text.as_bytes(), 0o600);
    written.ok_or_else(|| format!("{} could not be written", file.display()))
}

pub(super) fn install(agent: &Agent, me: &[String], env: &Env) -> Result<Status, Threw> {
    let words = agent.words(me);
    let given = words
        .iter()
        .copied()
        .chain(env.iter().map(|(_, value)| value.as_str()));
    // It would end the line, and start one of its own.
    if given
        .chain([agent.root.as_str()])
        .any(|text| text.contains(char::is_control))
    {
        let message = format!(
            "cannot install {}: a path or PATH has a line break in it",
            agent.what
        );
        return Err(Threw::usage(message));
    }
    let (resume, resume_file) = resume(agent);
    let installed = || -> Result<(), String> {
        let how = match agent.every {
            Some(_) => "Type=oneshot\n".to_owned(),
            None => format!("Restart=on-failure\nRestartSec=10\n{AT_START}"),
        };
        let unit = service(agent, words, env, agent.log, &how);
        // A listener is started again however often it failed, as when its network was long away.
        let head = format!(
            "[Unit]\nDescription=Mesa {} ({})\n",
            agent.what, agent.profile
        );
        write(
            &agent.file,
            &format!("{head}StartLimitIntervalSec=0\n\n{unit}"),
        )?;
        if let Some(every) = agent.every {
            let timer = format!(
                "{head}\n[Timer]\nOnActiveSec=1\nOnUnitActiveSec={every}\nAccuracySec=1\n\n[Install]\nWantedBy=timers.target\n"
            );
            write(&agent.timer(), &timer)?;
        }
        let mut again: Vec<&str> = me.iter().map(String::as_str).collect();
        again.extend(["--profile", &agent.profile, "--json", "resume", "--all"]);
        again.push("--interrupted");
        let how = format!("Type=oneshot\n{AT_START}");
        let unit = service(agent, again, env, "resume", &how);
        let about = "sessions a restart ended";
        let head = format!("[Unit]\nDescription=Mesa {about} ({})\n", agent.profile);
        write(&resume_file, &format!("{head}\n{unit}"))?;
        systemctl(&["daemon-reload"])?;
        systemctl(&["enable", &resume])?;
        systemctl(&["enable", "--now", &agent.unit()]).map(drop)
    };
    installed().map_err(|detail| {
        let _ = systemctl(&["disable", "--now", &agent.unit()]);
        remove(agent);
        // With lingering off and nobody signed in there is no systemd of the person's to ask.
        let why = unattended().map(|why| format!(" ({why})"));
        let why = why.unwrap_or_default();
        Threw::internal(format!("cannot install {}: {detail}{why}", agent.what))
    })?;
    status(agent)
}

/// The files of a service that no longer runs, and the resume unit after the profile's last one.
fn remove(agent: &Agent) {
    let _ = std::fs::remove_file(&agent.file);
    let _ = std::fs::remove_file(agent.timer());
    let left = super::LISTENERS
        .iter()
        .chain([&super::SCHEDULER])
        .any(|name| super::installed(&agent.home, name, &agent.profile));
    let (resume, file) = resume(agent);
    if !left && file.exists() {
        let _ = systemctl(&["disable", &resume]);
        let _ = std::fs::remove_file(file);
    }
    let _ = systemctl(&["daemon-reload"]);
}

pub(super) fn uninstall(agent: &Agent) -> Result<(), Threw> {
    if !agent.exists() {
        return Ok(());
    }
    let disabled = systemctl(&["disable", "--now", &agent.unit()]);
    if let Err(detail) = disabled
        && status(agent)?.loaded
    {
        return Err(Threw::internal(format!(
            "cannot stop {}: {detail}",
            agent.what
        )));
    }
    if agent.every.is_some() {
        // The run its timer started last.
        let _ = systemctl(&["stop", &format!("{}.service", agent.label)]);
    }
    remove(agent);
    Ok(())
}

/// After an update: every profile's listeners that run, started again on the new binary. The scheduler's
/// next run has it by itself, and what a service started is left alone.
pub fn renew_listeners() {
    let home = crate::profile::context::home();
    let units = std::fs::read_dir(Path::new(&home).join(UNITS));
    let names = units.into_iter().flatten().flatten();
    let names = names.filter_map(|unit| unit.file_name().into_string().ok());
    let listeners: Vec<String> = names
        .filter(|name| {
            let of = |listener: &&str| name.starts_with(&super::label(listener, ""));
            super::LISTENERS.iter().any(of) && name.ends_with(".service")
        })
        .collect();
    if !listeners.is_empty() {
        let listeners = listeners.iter().map(String::as_str);
        let args: Vec<&str> = ["try-restart"].into_iter().chain(listeners).collect();
        let _ = systemctl(&args);
    }
}

/// Whether the person's systemd runs with nobody signed in; none on a Mac, where it is no question.
fn lingering() -> Option<bool> {
    // SAFETY: as in `run`.
    let uid = unsafe { libc::geteuid() }.to_string();
    let args = ["show-user", &uid, "-p", "Linger", "--value"];
    system::linux().then(|| {
        let ran = run(LOGINCTL, &args);
        ran.ok && ran.stdout.trim() == "yes"
    })
}

/// What to say where a service was asked for and lingering is off; none on a Mac.
pub fn unattended() -> Option<String> {
    if lingering()? {
        return None;
    }
    let user = run("/usr/bin/id", &["-un"]).stdout;
    Some(format!(
        "it stops when you sign out of this machine and does not start with it, until an administrator runs once: sudo loginctl enable-linger {}",
        user.trim()
    ))
}

/// `program` run in a unit of its own, so that what it leaves running is in no service's and no sign-in's
/// unit and ends with neither. None on a Mac, where nothing ends with them; where lingering is off, as the
/// person's systemd then ends at sign-out with every unit in it; and when it did not work.
pub fn run_apart(program: &str, args: &[&str]) -> Option<Ran> {
    if !lingering()? {
        return None;
    }
    let unit = ["--user", "--scope", "--quiet", "--collect", "--", program];
    Some(run(SYSTEMD_RUN, &[&unit, args].concat())).filter(|ran| ran.ok)
}

#[cfg(test)]
mod tests {
    use super::{program, quoted};

    #[test]
    fn a_word_means_itself_in_a_unit() {
        assert_eq!(quoted(r#"a "b" \c 50%"#), r#""a \"b\" \\c 50%%""#);
        let line = program(vec!["/home/ada/my bin/mesa", "$HOME"]);
        assert_eq!(line, r#"ExecStart=":/home/ada/my bin/mesa" "$HOME""#);
    }
}
