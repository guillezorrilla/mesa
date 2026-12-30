use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};
// A per-read timeout alone lets a slow peer prolong the upgrade or a fragmented frame.
#[derive(Debug)]
pub(super) struct TimedSocket {
    tcp: TcpStream,
    deadline: Instant,
    pub(super) polling: bool,
}

impl TimedSocket {
    pub(super) fn connect(addr: SocketAddr, limit: Duration) -> io::Result<Self> {
        let deadline = Instant::now() + limit;
        Ok(Self {
            tcp: TcpStream::connect_timeout(&addr, limit)?,
            deadline,
            polling: false,
        })
    }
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
