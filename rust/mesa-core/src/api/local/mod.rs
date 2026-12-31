//! Two servers on this Mac, each for as long as its command runs: a mock that answers with saved
//! examples, and a capture that passes requests to one approved origin and shows them.
mod capture;
mod handler;
mod http;
mod mock;

use crate::cli::output::Failure;
use crate::shared::net::loopback;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::io::{BufRead, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

const LINE: u64 = 64 << 20;

/// What answers a connection. It may say what happened.
trait Server: Send + Sync + 'static {
    type Input: DeserializeOwned;
    /// How long this one may stay open.
    fn window(&self) -> Option<Duration>;
    fn serve(&self, stream: TcpStream, port: u16) -> Option<Value>;
    /// A later line on stdin.
    fn told(&self, line: &str) -> Result<Value, String>;
}

fn line(value: Value) -> Result<(), Failure> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{value}")
        .and_then(|_| out.flush())
        .map_err(|_| Failure::internal("Reader closed."))
}

fn read_line() -> Option<String> {
    let mut text = String::new();
    let size = std::io::stdin()
        .lock()
        .take(LINE)
        .read_line(&mut text)
        .ok()?;
    (size > 0 && (size as u64) < LINE).then_some(text)
}

fn listen(port: u16) -> Result<(TcpListener, u16), String> {
    let local = loopback::listen(port).map_err(|_| "This port is in use. Choose another one.")?;
    let port = local.port;
    let listener = local.into_listener();
    listener
        .set_nonblocking(true)
        .map_err(|_| "Could not listen on this Mac.")?;
    Ok((listener, port))
}

/// Read the setup after `ready`, then print a line for each request until stopped.
fn run<S: Server>(
    start: impl FnOnce(S::Input) -> Result<(S, u16), String>,
) -> Result<ExitCode, Failure> {
    line(json!({"type":"ready"}))?;
    let begun = read_line()
        .and_then(|text| serde_json::from_str(&text).ok())
        .ok_or_else(|| "Send the setup as one JSON line of up to 64 MiB.".to_owned())
        .and_then(start)
        .and_then(|(server, port)| Ok((server, listen(port)?)));
    let (server, (listener, port)) = match begun {
        Ok(begun) => begun,
        Err(reason) => {
            line(json!({"type":"end","ok":false,"reason":reason}))?;
            return Ok(ExitCode::FAILURE);
        }
    };
    let server = Arc::new(server);
    line(json!({"type":"listening","url":format!("http://127.0.0.1:{port}")}))?;
    let (tx, events) = channel();
    let (told, said) = (server.clone(), tx.clone());
    std::thread::spawn(move || {
        while let Some(text) = read_line() {
            let event = told
                .told(&text)
                .unwrap_or_else(|reason| json!({"type":"refused","reason":reason}));
            if said.send(event).is_err() {
                break;
            }
        }
    });
    let until = server.window().map(|window| Instant::now() + window);
    while until.is_none_or(|until| Instant::now() < until) {
        match listener.accept() {
            Ok((stream, _)) => answer(&server, stream, port, tx.clone()),
            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
        while let Ok(event) = events.recv_timeout(Duration::from_millis(5)) {
            line(event)?;
        }
    }
    line(json!({"type":"end","ok":true}))?;
    Ok(ExitCode::SUCCESS)
}

fn answer<S: Server>(server: &Arc<S>, stream: TcpStream, port: u16, tx: Sender<Value>) {
    let server = server.clone();
    std::thread::spawn(move || {
        if let Some(event) = server.serve(stream, port) {
            let _ = tx.send(event);
        }
    });
}

pub(super) fn mock() -> Result<ExitCode, Failure> {
    run(mock::Mock::start)
}

pub(super) fn capture() -> Result<ExitCode, Failure> {
    run(capture::Capture::start)
}
