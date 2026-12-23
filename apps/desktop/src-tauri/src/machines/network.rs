//! What tells that a kept connection may be dead: the Mac slept, or is on another network.

use std::net::{IpAddr, UdpSocket};
use std::time::{Duration, Instant, SystemTime};

/// More than any timer is late by.
const SLEPT: Duration = Duration::from_secs(5);

/// The clocks and the network at one look.
pub struct Seen {
    awake: Instant,
    wall: SystemTime,
    address: Option<IpAddr>,
}

impl Seen {
    pub fn now() -> Seen {
        Seen {
            awake: Instant::now(),
            wall: SystemTime::now(),
            address: address(),
        }
    }

    /// Whether the Mac slept or got on a network since the last look.
    pub fn changed(&mut self) -> bool {
        let now = Seen::now();
        let changed = differs(self, &now);
        *self = now;
        changed
    }
}

/// `Instant` stands still while the Mac sleeps, and the wall clock does not.
fn differs(last: &Seen, now: &Seen) -> bool {
    let awake = now.awake.saturating_duration_since(last.awake);
    let wall = now.wall.duration_since(last.wall).unwrap_or_default();
    wall > awake + SLEPT || (now.address.is_some() && now.address != last.address)
}

/// This Mac's address on the way out. Connecting a UDP socket sends nothing; the address asked for
/// is one kept for documents.
fn address() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    Some(socket.local_addr().ok()?.ip())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sleep_and_a_new_network_are_seen_and_a_lost_one_is_not() {
        let start = Seen::now();
        let at = |awake: u64, wall: u64, address: Option<[u8; 4]>| Seen {
            awake: start.awake + Duration::from_secs(awake),
            wall: start.wall + Duration::from_secs(wall),
            address: address.map(IpAddr::from),
        };
        let home = Some([10, 0, 0, 2]);
        let last = at(0, 0, home);
        assert!(!differs(&last, &at(2, 2, home)));
        assert!(differs(&last, &at(2, 600, home)));
        assert!(differs(&last, &at(2, 2, Some([10, 0, 1, 7]))));
        assert!(!differs(&last, &at(2, 2, None)));
        assert!(differs(&at(0, 0, None), &at(2, 2, home)));
    }
}
