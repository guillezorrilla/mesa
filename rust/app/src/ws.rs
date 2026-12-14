//! protocol/mailbox.ts `webSocketConnect`: the runtime's WebSocket, opened to a `ws://` or
//! `wss://` URL on a thread of its own. Its events (open, each text frame, close) go to `on` as
//! they come, from that thread; `send` and `close` may be called from any thread. TLS is
//! rustls with Mozilla's roots (webpki-roots), the roots Node's own WebSocket trusts.

use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::Duration;

use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

/// What a socket tells its side.
pub enum Event {
    Open,
    Message(String),
    Close,
}

enum Out {
    Text(String),
    Close,
}

/// One socket: sends queue for its thread, which writes them between reads.
#[derive(Clone)]
pub struct Socket {
    out: Sender<Out>,
}

impl Socket {
    pub fn send(&self, data: String) {
        let _ = self.out.send(Out::Text(data));
    }

    /// Lets the socket go: a close frame, then its thread ends with no further event.
    pub fn close(&self) {
        let _ = self.out.send(Out::Close);
    }
}

/// How long a read waits before the thread looks for sends.
const POLL: Duration = Duration::from_millis(20);

/// `new WebSocket(url)` with its handlers: a socket that does not open is a close, as the
/// runtime's `onclose` after its `onerror`.
pub fn connect(url: &str, on: impl FnMut(Event) + Send + 'static) -> Socket {
    let (out, sends) = channel();
    let url = url.to_owned();
    std::thread::spawn(move || run(&url, sends, on));
    Socket { out }
}

fn run(url: &str, sends: Receiver<Out>, mut on: impl FnMut(Event)) {
    let Ok((mut socket, _)) = tungstenite::connect(url) else {
        return on(Event::Close);
    };
    let tcp: &TcpStream = match socket.get_ref() {
        MaybeTlsStream::Plain(tcp) => tcp,
        MaybeTlsStream::Rustls(tls) => tls.get_ref(),
        _ => return on(Event::Close),
    };
    if tcp.set_read_timeout(Some(POLL)).is_err() {
        return on(Event::Close);
    }
    on(Event::Open);
    loop {
        match pump(&mut socket, &sends) {
            Pumped::Going(Some(text)) => on(Event::Message(text)),
            Pumped::Going(None) => {}
            Pumped::LetGo => return,
            Pumped::Closed => return on(Event::Close),
        }
    }
}

enum Pumped {
    Going(Option<String>),
    LetGo,
    Closed,
}

/// Writes what waits to go, then reads one frame, or nothing within POLL.
fn pump(socket: &mut WebSocket<MaybeTlsStream<TcpStream>>, sends: &Receiver<Out>) -> Pumped {
    loop {
        match sends.try_recv() {
            Ok(Out::Text(data)) => {
                if socket.send(Message::text(data)).is_err() {
                    return Pumped::Closed;
                }
            }
            Ok(Out::Close) | Err(TryRecvError::Disconnected) => {
                let _ = socket.close(None);
                let _ = socket.flush();
                return Pumped::LetGo;
            }
            Err(TryRecvError::Empty) => break,
        }
    }
    match socket.read() {
        Ok(Message::Text(text)) => Pumped::Going(Some(text.as_str().to_owned())),
        // The runtime's binaryType is "blob": String(event.data) of one.
        Ok(Message::Binary(_)) => Pumped::Going(Some("[object Blob]".into())),
        Ok(Message::Close(_)) => Pumped::Closed,
        Ok(_) => Pumped::Going(None),
        Err(tungstenite::Error::Io(e))
            if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
        {
            match socket.flush() {
                Err(tungstenite::Error::Io(e)) if e.kind() != ErrorKind::WouldBlock => {
                    Pumped::Closed
                }
                _ => Pumped::Going(None),
            }
        }
        Err(_) => Pumped::Closed,
    }
}
