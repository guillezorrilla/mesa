//! A machine at a cloud whose own gateway costs, or is not there: SSH goes straight to it, from this Mac's address
//! as the internet sees it, and from no other.

use std::net::Ipv4Addr;

use super::made::Made;
use super::refused::Refused;
use crate::shared::net::http;

/// Amazon's page that says which address asks.
pub const WHO_ASKS: &str = "https://checkip.amazonaws.com";

/// As a range of one address.
pub fn only() -> Result<String, Refused> {
    // Past the person's proxy and ~/.curlrc, as `ssh` goes past them.
    let said = http::closed("GET", WHO_ASKS, &[], None);
    let said = said.ok().filter(http::Response::ok);
    let address = said.and_then(|said| said.body.trim().parse().ok());
    let address = address.filter(of_one_computer).ok_or_else(|| {
        let message = format!("Mesa could not read this Mac's IPv4 address from {WHO_ASKS}, and the machine must let in only that one. Is this Mac online?");
        Refused::new("no-address", message)
    })?;
    Ok(format!("{address}/32"))
}

/// Not one that stands for many, or that the internet does not carry.
fn of_one_computer(address: &Ipv4Addr) -> bool {
    !(address.is_unspecified()
        || address.is_private()
        || address.is_loopback()
        || address.is_link_local()
        || address.is_broadcast()
        || address.is_multicast())
}

/// What to look at when such a machine does not answer.
pub const SILENT: &str = "@NAME@ does not answer. Is it on at its cloud? If this Mac is on another network now, the machine is closed to it: choose Let this Mac in again in Settings, Machines, or run mesa machines let-in @NAME@.";

/// The options of `ssh` that lead there. It is known by the name its key is kept under: the cloud may give it
/// another address, and it stays the same machine.
pub fn way(name: &str, made: &Made) -> Vec<String> {
    // One with no address yet goes nowhere.
    let address = made.address.as_deref().unwrap_or("mesa.invalid");
    vec![
        format!("HostKeyAlias={name}.{}", made.project),
        format!("HostName={address}"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_of_many_is_not_this_macs() {
        for (address, one) in [
            ("198.51.100.7", true),
            ("0.0.0.0", false),
            ("10.0.0.8", false),
            ("192.168.1.2", false),
            ("127.0.0.1", false),
        ] {
            assert_eq!(of_one_computer(&address.parse().unwrap()), one, "{address}");
        }
    }
}
