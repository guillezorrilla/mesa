//! One local text socket per invocation. Only an explicit follow accepts more sends.
use super::{Emit, Resolved};
use super::{messages::Messages, socket_io};
use serde_json::json;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};

use std::time::{Duration, Instant};
use tungstenite::client::{IntoClientRequest, client_with_config};
use tungstenite::http::HeaderName;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error, Message};

const FAILED: &str = "WebSocket connection failed. Check the peer and timeout.";
pub(super) fn send(
    mut request: Resolved<'_>,
    addr: SocketAddr,
    timeout: u64,
    expected: &str,
    event: Option<&str>,
    follow: bool,
    emit: &mut Emit<'_>,
) -> Result<(), String> {
    if let Some(name) = event {
        socket_io::prepare(&mut request.url, name)?;
    }
    let mut upgrade = request
        .url
        .as_str()
        .into_client_request()
        .map_err(|_| FAILED)?;
    for (key, value) in request.headers {
        let key = HeaderName::from_bytes(key.as_bytes()).map_err(|_| FAILED)?;
        if matches!(key.as_str(), "upgrade" | "connection")
            || key.as_str().starts_with("sec-websocket-")
        {
            return Err("WebSocket handshake headers are set automatically.".into());
        }
        upgrade
            .headers_mut()
            .append(key, value.parse().map_err(|_| "Invalid WebSocket header.")?);
    }
    let limit = Duration::from_millis(timeout);
    let start = Instant::now();
    let tcp = TcpStream::connect_timeout(&addr, limit).map_err(|_| FAILED)?;
    let tcp = TimedSocket {
        tcp,
        deadline: start + limit,
        polling: false,
    };
    let config = WebSocketConfig::default()
        .max_frame_size(Some(4 << 20))
        .max_message_size(Some(4 << 20));
    let (mut socket, _) = client_with_config(upgrade, tcp, Some(config))
        .map_err(|_| "WebSocket upgrade failed. Check the URL and authorization.")?;
    if event.is_some() {
        socket_io::join(&mut socket)?;
    }
    socket.get_mut().polling = true;
    emit(json!({"type":"connected"}))?;
    let mut messages = Messages::new(request.body, expected, follow);
    while start.elapsed() < limit {
        if let Some(text) = messages.next()? {
            let packet = match event {
                Some(name) => format!("42{}", json!([name, text])),
                None => text.clone(),
            };
            socket.send(Message::text(packet)).map_err(|_| FAILED)?;
            messages.record("Sent", &text, emit)?;
        }
        match socket.read() {
            Ok(Message::Text(text)) => {
                if event.is_some() {
                    let Some(data) = socket_io::receive(&mut socket, &text)? else {
                        continue;
                    };
                    messages.record("Received", data, emit)?;
                } else {
                    messages.record("Received", &text, emit)?;
                }
                if !follow {
                    socket.close(None).map_err(|_| FAILED)?;
                    return Ok(());
                }
            }
            Ok(Message::Close(frame)) => {
                let _ = socket.flush();
                let code = frame.map(|frame| u16::from(frame.code));
                emit(json!({"type":"closed","code":code}))?;
                if code.is_some_and(|code| !matches!(code, 1000 | 1001)) {
                    return Err("The peer closed the WebSocket with an error.".into());
                }
                return Ok(());
            }
            Ok(Message::Binary(_)) => return Err("This client accepts text frames only.".into()),
            Ok(_) => {}
            Err(Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return Err(FAILED.into()),
        }
    }
    Err("WebSocket timed out. Connect again to start a new session.".into())
}

// A per-read timeout alone lets a slow peer prolong the upgrade or a fragmented frame.
#[derive(Debug)]
struct TimedSocket {
    tcp: TcpStream,
    deadline: Instant,
    polling: bool,
}

impl TimedSocket {
    fn remaining(&self) -> io::Result<Duration> {
        self.deadline
            .checked_duration_since(Instant::now())
            .filter(|left| !left.is_zero())
            .ok_or_else(|| ErrorKind::TimedOut.into())
    }
}

impl Read for TimedSocket {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.remaining()?;
        let wait = if self.polling {
            left.min(Duration::from_millis(50))
        } else {
            left
        };
        self.tcp.set_read_timeout(Some(wait))?;
        self.tcp.read(buf)
    }
}

impl Write for TimedSocket {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.tcp.set_write_timeout(Some(self.remaining()?))?;
        self.tcp.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.tcp.flush()
    }
}
