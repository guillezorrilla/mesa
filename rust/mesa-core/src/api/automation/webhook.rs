//! One opt-in delivery per profile. A replay consumes the saved event before sending.
use super::mock::{self, Attempt, Exchange};
use super::wire::{self, Input};
use crate::agents::ask::Named;
use crate::cli::output::Failure;
use crate::shared::net::loopback;
use crate::shared::state::{self, Lock};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::ErrorKind;
use std::path::Path;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(60);

#[derive(Deserialize, Serialize)]
#[serde(tag = "state", rename_all = "camelCase", deny_unknown_fields)]
enum Slot {
    Listening {
        token: String,
        port: u16,
        until: i64,
        pid: u32,
    },
    Captured {
        id: String,
        ok: bool,
        at: i64,
        /// Events captured before retention stay until they are cleared or replayed.
        #[serde(default)]
        until: Option<i64>,
    },
}

fn failed() -> Failure {
    Failure::internal("Cannot access the local webhook.")
}

fn read(path: &Path) -> Result<Option<Slot>, Failure> {
    let Some(raw) = state::read_json(path).ok_or_else(failed)? else {
        return Ok(None);
    };
    let slot = Slot::deserialize(&raw).map_err(|_| failed())?;
    match &slot {
        Slot::Listening {
            token, until, pid, ..
        } => {
            if !state::is_uuid(token)
                || *until <= state::now_ms()
                || !crate::shared::process::alive(f64::from(*pid))
            {
                return Ok(None);
            }
        }
        Slot::Captured {
            until: Some(until), ..
        } if *until <= state::now_ms() => return Ok(None),
        Slot::Captured { id, .. } if !state::is_uuid(id) => return Err(failed()),
        _ => {}
    }
    Ok(Some(slot))
}

pub(super) fn inspect(path: &Path) -> Result<Value, Failure> {
    match read(path)? {
        Some(Slot::Listening {
            port, token, until, ..
        }) => Ok(json!({
            "state":"listening", "url":format!("http://127.0.0.1:{port}/hook/{token}"), "until":until
        })),
        other => Ok(json!(other)),
    }
}

fn reserve(path: &Path) -> Result<Lock, Failure> {
    Lock::wait_file(path, 0)
        .ok_or_else(failed)?
        .map_err(|_| Failure::usage("A webhook operation is in progress."))
}

/// Delete an expired event, or what a stopped receiver left.
pub(super) fn prune(path: &Path) {
    if path.is_file()
        && matches!(read(path), Ok(None))
        && let Ok(_guard) = reserve(path)
        && matches!(read(path), Ok(None))
    {
        let _ = std::fs::remove_file(path);
    }
}

pub(super) fn capture(
    path: &Path,
    running: &Named,
    keep_hours: u16,
) -> Result<&'static str, Failure> {
    if !(1..=168).contains(&keep_hours) {
        return Err(Failure::usage("Keep a webhook for 1 to 168 hours."));
    }
    let _guard = reserve(path)?;
    if read(path)?.is_some() {
        return Err(Failure::usage(
            "Clear or replay the captured webhook first.",
        ));
    }
    let local = loopback::listen(0).map_err(|_| failed())?;
    let port = local.port;
    let listener = local.into_listener();
    listener.set_nonblocking(true).map_err(|_| failed())?;
    let token = state::new_uuid()?;
    let route = format!("/hook/{token}");
    let until = state::now_ms() + WAIT.as_millis() as i64;
    let started = Instant::now();
    let save = |slot: Slot| state::written(path, json!(slot).to_string().as_bytes(), 0o600);
    save(Slot::Listening {
        token,
        port,
        until,
        pid: std::process::id(),
    })?;
    let expired = || started.elapsed() >= WAIT || state::now_ms() >= until;
    while !expired() && !running.cancelled() {
        match listener.accept() {
            Ok((mut stream, _)) => {
                if let Some(Input::Post(ok)) = wire::receive(&mut stream, port, &route)
                    && !running.cancelled()
                    && !expired()
                {
                    let at = state::now_ms();
                    save(Slot::Captured {
                        id: state::new_uuid()?,
                        ok,
                        at,
                        until: Some(at + i64::from(keep_hours) * 3_600_000),
                    })?;
                    wire::reply(stream, "202 Accepted", "{}");
                    return Ok("captured");
                }
                wire::reply(stream, "404 Not Found", "{}");
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(20))
            }
            Err(_) => {
                std::fs::remove_file(path).map_err(|_| failed())?;
                return Err(failed());
            }
        }
    }
    std::fs::remove_file(path).map_err(|_| failed())?;
    Ok(if running.cancelled() {
        "cancelled"
    } else {
        "expired"
    })
}

pub(super) fn consume(path: &Path, id: &str, replay: bool) -> Result<Option<Attempt>, Failure> {
    let _guard = reserve(path)?;
    let Some(Slot::Captured { id: saved, ok, .. }) = read(path)? else {
        return Err(Failure::usage("No webhook to consume."));
    };
    if saved != id {
        return Err(Failure::usage(
            "The captured webhook changed. Inspect it again.",
        ));
    }
    std::fs::remove_file(path).map_err(|_| failed())?;
    Ok(replay.then(|| mock::send(Exchange::Verify(ok), None)))
}
