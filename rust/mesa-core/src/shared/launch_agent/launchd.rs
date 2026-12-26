//! The services on a Mac: this profile's logged-in GUI LaunchAgents, through /usr/bin/id and
//! /bin/launchctl.

use super::{Agent, Env, Status, Step, Threw, run};

/// A service's file under the home.
pub(super) fn file(label: &str) -> String {
    format!("Library/LaunchAgents/{label}.plist")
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

fn domain() -> Result<String, Threw> {
    let uid = run("/usr/bin/id", &["-u"]);
    let id = crate::shared::formats::schema::js_trim(&uid.stdout);
    if !uid.ok || id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Threw::internal(
            "cannot resolve the logged-in user for launchd",
        ));
    }
    Ok(format!("gui/{id}"))
}

pub(super) fn status(agent: &Agent) -> Result<Status, Threw> {
    if !agent.exists() {
        return Ok(Status {
            loaded: false,
            pid: None,
        });
    }
    let target = format!("{}/{}", domain()?, agent.label);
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

/// The plist's ProgramArguments, by which one that runs this Mesa CLI is known.
pub(super) fn program(agent: &Agent, me: &[String]) -> String {
    let strings: String = agent.words(me).into_iter().map(string).collect();
    format!("<key>ProgramArguments</key><array>{strings}</array>")
}

pub(super) fn start(agent: &Agent) -> Result<Status, Threw> {
    let user = domain()?;
    if !status(agent)?.loaded {
        run(
            "/bin/launchctl",
            &["bootstrap", &user, agent.file.to_str().unwrap_or_default()],
        );
    }
    run(
        "/bin/launchctl",
        &["kickstart", &format!("{user}/{}", agent.label)],
    );
    status(agent)
}

pub(super) fn restart(agent: &Agent) -> Result<(), Threw> {
    let target = format!("{}/{}", domain()?, agent.label);
    run("/bin/launchctl", &["kickstart", "-k", &target]);
    Ok(())
}

pub(super) fn install(agent: &Agent, me: &[String], env: &Env) -> Step<Status> {
    let vars: String = env
        .iter()
        .map(|(k, v)| format!("<key>{}</key>{}", xml(k), string(v)))
        .collect();
    let log = |stream: &str| format!("{}/{}-{stream}.log", agent.root, agent.log);
    let fields = [
        format!("<key>Label</key>{}", string(&agent.label)),
        program(agent, me),
        format!("<key>WorkingDirectory</key>{}", string(&agent.root)),
        format!("<key>EnvironmentVariables</key><dict>{vars}</dict>"),
        match agent.every {
            None => "<key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict><key>RunAtLoad</key><true/>".into(),
            Some(every) => format!("<key>StartInterval</key><integer>{every}</integer><key>RunAtLoad</key><true/>"),
        },
        format!("<key>StandardOutPath</key>{}", string(&log("stdout"))),
        format!("<key>StandardErrorPath</key>{}", string(&log("stderr"))),
    ];
    if let Err(e) = std::fs::create_dir_all(agent.file.parent()?) {
        return Some(Err(Threw::internal(e.to_string())));
    }
    let user = match domain() {
        Ok(user) => user,
        Err(threw) => return Some(Err(threw)),
    };
    let text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>{}</dict></plist>\n",
        fields.concat()
    );
    crate::shared::state::write_atomic(&agent.file, text.as_bytes(), 0o600)?;
    let plist = agent.file.to_str()?;
    if let Err(detail) =
        crate::shared::process::exec("/bin/launchctl", &["bootstrap", &user, plist], 5, None)?
    {
        let _ = std::fs::remove_file(&agent.file);
        let message = format!("cannot install {}: {detail}", agent.what);
        return Some(Err(Threw::internal(message)));
    }
    Some(status(agent))
}

/// `uninstall`: launchd lets it go, then the plist goes.
pub(super) fn uninstall(agent: &Agent) -> Result<(), Threw> {
    let target = format!("{}/{}", domain()?, agent.label);
    // A run this process cannot wait on reads as one that failed with no detail.
    let ran = crate::shared::process::exec("/bin/launchctl", &["bootout", &target], 5, None)
        .unwrap_or_else(|| Err(String::new()));
    if let Err(detail) = ran
        && status(agent)?.loaded
    {
        return Err(Threw::internal(format!(
            "cannot unload {}: {detail}",
            agent.what
        )));
    }
    let _ = std::fs::remove_file(&agent.file);
    Ok(())
}
