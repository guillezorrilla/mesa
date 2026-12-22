//! protocol/mailbox.ts `webSocketConnect`: the runtime's WebSocket, opened to a `ws://` or
//! `wss://` URL on a thread of its own. Its events (open, each text frame, close) go to `on` as
//! they come, from that thread; `send` and `close` may be called from any thread. TLS is
//! rustls with Mozilla's roots (webpki-roots), the roots Node's own WebSocket trusts.

use std::io::ErrorKind;
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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

/// How often an open socket asks whether the Managed config still allows it.
const ASK: Duration = Duration::from_secs(1);

/// `new WebSocket(url)` with its handlers: a socket that does not open is a close, as the
/// runtime's `onclose` after its `onerror`. `rule` is the managed key that turns off what it is for:
/// then, and while the managed config is broken, it does not open, and closes when it is open.
pub fn connect(url: &str, rule: &'static str, on: impl FnMut(Event) + Send + 'static) -> Socket {
    opened(url, rule, None, on)
}

/// `connect` to a peer that may die without a close: after `quiet` with no frame of any kind it is
/// pinged, and after as long again with no answer it is closed.
pub fn connect_watched(
    url: &str,
    rule: &'static str,
    quiet: Duration,
    on: impl FnMut(Event) + Send + 'static,
) -> Socket {
    opened(url, rule, Some(quiet), on)
}

fn opened(
    url: &str,
    rule: &'static str,
    quiet: Option<Duration>,
    on: impl FnMut(Event) + Send + 'static,
) -> Socket {
    let (out, sends) = channel();
    let url = url.to_owned();
    std::thread::spawn(move || run(&url, rule, quiet, sends, on));
    Socket { out }
}

fn run(
    url: &str,
    rule: &str,
    quiet: Option<Duration>,
    sends: Receiver<Out>,
    mut on: impl FnMut(Event),
) {
    let refused = || crate::profile::managed::rules::on(rule).is_err();
    if refused() {
        return on(Event::Close);
    }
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
    let (mut heard, mut pinged) = (Instant::now(), false);
    let mut asked = Instant::now();
    loop {
        if asked.elapsed() > ASK {
            if refused() {
                return on(Event::Close);
            }
            asked = Instant::now();
        }
        let pumped = pump(&mut socket, &sends);
        match (&pumped, quiet) {
            (Pumped::Going(_), _) => (heard, pinged) = (Instant::now(), false),
            (Pumped::Idle, Some(quiet)) if heard.elapsed() > quiet * 2 => {
                return on(Event::Close);
            }
            (Pumped::Idle, Some(quiet)) if !pinged && heard.elapsed() > quiet => {
                pinged = true;
                if socket.send(Message::Ping(Default::default())).is_err() {
                    return on(Event::Close);
                }
            }
            _ => {}
        }
        match pumped {
            Pumped::Going(Some(text)) => on(Event::Message(text)),
            Pumped::Going(None) | Pumped::Idle => {}
            Pumped::LetGo => return,
            Pumped::Closed => return on(Event::Close),
        }
    }
}

/// direct-socket.ts `wsDirectListen`'s server: its port, and its stop, which lets every peer go.
pub struct Server {
    pub port: u16,
    stop: Arc<AtomicBool>,
    peers: Arc<Mutex<Vec<Socket>>>,
}

impl Server {
    pub fn close(&self) {
        self.stop.store(true, Ordering::SeqCst);
        for peer in self.peers.lock().map(|p| p.clone()).unwrap_or_default() {
            peer.close();
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.close();
    }
}

/// A WebSocket server on a free port at `on` (`[::]:0`: every interface, IPv4 peers too), refusing a peer
/// `admit` does not, all of them once the managed `rule` turns it off, and any message over `max` bytes; each socket a peer opens goes to `accept`,
/// which gives the handler of its events (each text frame, its close), run on its own thread.
pub fn serve(
    on: &str,
    rule: &'static str,
    max: usize,
    admit: fn(IpAddr) -> bool,
    accept: impl Fn(Socket) -> Box<dyn FnMut(Event) + Send> + Send + 'static,
) -> std::io::Result<Server> {
    let listener = TcpListener::bind(on)?;
    let port = listener.local_addr()?.port();
    listener.set_nonblocking(true)?;
    let stop = Arc::new(AtomicBool::new(false));
    let peers: Arc<Mutex<Vec<Socket>>> = Arc::default();
    let (stopped, held) = (stop.clone(), peers.clone());
    std::thread::spawn(move || {
        let mut asked = Instant::now();
        let mut shut = false;
        while !stopped.load(Ordering::SeqCst) {
            if asked.elapsed() > ASK {
                let refused = crate::profile::managed::rules::on(rule);
                shut = refused.is_err();
                if shut {
                    for peer in held.lock().map(|p| p.clone()).unwrap_or_default() {
                        peer.close();
                    }
                }
                // A broken managed config may be mended, and peers are taken again then.
                if crate::profile::managed::rules::ends(refused).is_some() {
                    return;
                }
                asked = Instant::now();
            }
            let Ok((tcp, from)) = listener.accept() else {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            };
            if shut || !admit(from.ip()) || tcp.set_nonblocking(false).is_err() {
                continue;
            }
            let (out, sends) = channel();
            let socket = Socket { out };
            if let Ok(mut p) = held.lock() {
                p.push(socket.clone());
            }
            let on = accept(socket);
            std::thread::spawn(move || peer(tcp, max, sends, on));
        }
    });
    Ok(Server { port, stop, peers })
}

/// An accepted socket's thread: the handshake, then its frames until it closes or is let go.
fn peer(tcp: TcpStream, max: usize, sends: Receiver<Out>, mut on: Box<dyn FnMut(Event) + Send>) {
    let config = tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(max))
        .max_frame_size(Some(max));
    let Ok(mut socket) = tungstenite::accept_with_config(MaybeTlsStream::Plain(tcp), Some(config))
    else {
        return on(Event::Close);
    };
    if let MaybeTlsStream::Plain(tcp) = socket.get_ref()
        && tcp.set_read_timeout(Some(POLL)).is_err()
    {
        return on(Event::Close);
    }
    loop {
        match pump(&mut socket, &sends) {
            Pumped::Going(Some(text)) => on(Event::Message(text)),
            Pumped::Going(None) | Pumped::Idle => {}
            Pumped::LetGo => return on(Event::Close),
            Pumped::Closed => return on(Event::Close),
        }
    }
}

enum Pumped {
    /// A frame came: a text's, or none that its side hears of.
    Going(Option<String>),
    Idle,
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
                _ => Pumped::Idle,
            }
        }
        Err(_) => Pumped::Closed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_watched_socket_closes_when_its_peer_goes_silent() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (events, heard) = channel();
        // Long enough that a busy machine answers the ping in time.
        let quiet = Duration::from_secs(1);
        let _socket = connect_watched(&url, "slack.enabled", quiet, move |event| {
            let _ = events.send(matches!(event, Event::Close));
        });
        let mut peer = tungstenite::accept(listener.accept().unwrap().0).unwrap();
        assert!(!heard.recv().unwrap(), "it opens");
        // Reading answers its ping, which keeps it.
        assert!(matches!(peer.read(), Ok(Message::Ping(_))));
        peer.flush().unwrap();
        assert!(heard.recv_timeout(quiet).is_err());
        // Then the peer reads no more, and never closes.
        let silent = Duration::from_secs(20);
        assert_eq!(heard.recv_timeout(silent), Ok(true));
    }
}
