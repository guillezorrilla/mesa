//! The machine the window shows in place of this Mac, and the connection to it: one at a time, as
//! one window shows one place. Everything the page asks names the place it is for, so a call sent
//! before a switch never lands in another.

mod connection;
mod network;

use std::process::Command;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, State};

pub use connection::{away, Answer, Connection};
use connection::{Status, Told, TIMING};

#[derive(Default)]
pub struct Machines {
    shown: Mutex<Option<(String, Arc<Connection>)>>,
}

impl Machines {
    /// The connection to `machine`. None when the window shows something else.
    pub fn of(&self, machine: &str) -> Option<Arc<Connection>> {
        let shown = self.shown.lock().unwrap();
        let (name, connection) = shown.as_ref()?;
        (name == machine).then(|| connection.clone())
    }

    /// `mesa <args>` on `machine`, which never falls back to this Mac's.
    pub fn run(
        &self,
        machine: &str,
        args: &[String],
        stdin: Option<&str>,
        limit_ms: Option<u64>,
    ) -> Result<Value, String> {
        match self.of(machine) {
            Some(connection) => connection.call(args, stdin, limit_ms),
            None => Ok(away()),
        }
    }

    pub fn close(&self) {
        if let Some((_, connection)) = self.shown.lock().unwrap().take() {
            connection.close();
        }
    }
}

/// `mesa --machine <name> serve`, which becomes the one SSH command core writes.
fn serve(machine: &str) -> Result<Command, String> {
    let mut command = crate::bridge::mesa()?;
    command.args(["--machine", machine, "serve"]);
    Ok(command)
}

/// The argv that runs `words` in a terminal on `machine`.
pub fn terminal(machine: &str, words: Vec<String>) -> Result<Vec<String>, String> {
    let mesa = crate::bridge::mesa()?;
    let program = mesa.get_program().to_string_lossy().into_owned();
    let mut argv = vec![program];
    argv.extend(["machines", "terminal", machine, "--"].map(String::from));
    argv.extend(words);
    Ok(argv)
}

/// The words that install what is left on `machine`: `mesa` alone knows the command.
pub fn install(machine: &str) -> Result<Vec<String>, String> {
    let mesa = crate::bridge::mesa()?;
    let mut argv = vec![mesa.get_program().to_string_lossy().into_owned()];
    argv.extend(["machines", "install", "--", machine].map(String::from));
    Ok(argv)
}

/// The words that show `agent`'s own first questions on `machine`.
pub fn welcome(machine: &str, agent: &str) -> Result<Vec<String>, String> {
    let mesa = crate::bridge::mesa()?;
    let mut argv = vec![mesa.get_program().to_string_lossy().into_owned()];
    argv.extend(["machines", "welcome", "--", machine, agent].map(String::from));
    Ok(argv)
}

/// Before a copy that failed is tried again.
const AGAIN: Duration = Duration::from_secs(5);

/// Brings this Mac's copy of `machine`'s vault in step after each news given to it, if there is a copy,
/// then says `machine://vault`. News that comes while it works is one more turn, and one that failed is tried
/// again. It ends with its sender.
fn keep_copy(app: AppHandle, machine: String) -> Sender<()> {
    let (news, heard) = channel();
    std::thread::spawn(move || {
        let mut failed = false;
        loop {
            let ended = match failed {
                true => heard.recv_timeout(AGAIN) == Err(RecvTimeoutError::Disconnected),
                false => heard.recv().is_err(),
            };
            if ended {
                return;
            }
            while heard.try_recv().is_ok() {}
            let words = ["--json", "machines", "vault", "sync", "--if-copied", "--"];
            let args: Vec<String> = words
                .map(String::from)
                .into_iter()
                .chain([machine.clone()])
                .collect();
            // One that failed leaves the copy and when it was in step.
            failed = !crate::bridge::run(&args, None).is_ok_and(|said| said["ok"] == true);
            let _ = app.emit("machine://vault", &machine);
        }
    });
    news
}

#[derive(Clone, Serialize)]
struct Of {
    machine: String,
    #[serde(flatten)]
    status: Status,
}

/// Shows `machine`, connecting to it, or this Mac again with none; the state of its connection,
/// whose changes come as `machine://status`, and those of its sessions as `machine://sessions`.
#[tauri::command]
pub fn machine_show(
    app: AppHandle,
    machines: State<'_, Machines>,
    machine: Option<String>,
) -> Option<Status> {
    let Some(name) = machine else {
        machines.close();
        return None;
    };
    if let Some(connection) = machines.of(&name) {
        return Some(connection.status());
    }
    machines.close();
    let (there, told) = (name.clone(), name.clone());
    let vault = keep_copy(app.clone(), name.clone());
    let connection = Connection::open(
        Box::new(move || serve(&there)),
        Box::new(move |news| {
            let _ = match news {
                Told::Status(status) => app.emit(
                    "machine://status",
                    Of {
                        machine: told.clone(),
                        status,
                    },
                ),
                Told::Sessions => app.emit("machine://sessions", &told),
                Told::Vault => {
                    let _ = vault.send(());
                    Ok(())
                }
            };
        }),
        TIMING,
    );
    let status = connection.status();
    *machines.shown.lock().unwrap() = Some((name, connection));
    Some(status)
}

/// Tries now, as the person asked.
#[tauri::command]
pub fn machine_connect(machines: State<'_, Machines>, machine: String) {
    if let Some(connection) = machines.of(&machine) {
        connection.connect();
    }
}
