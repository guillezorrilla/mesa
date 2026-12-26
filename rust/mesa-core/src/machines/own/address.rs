//! `user@address`, with a port when it is not SSH's own: checked, so no part of it is an option of `ssh`
//! nor anything a shell reads.

use std::net::{Ipv4Addr, Ipv6Addr};

use crate::cli::output::Failure;
use crate::machines::store::{Way, valid};

pub const PORT: u16 = 22;

#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    pub user: String,
    /// A name or an address, an IPv6 one without its brackets.
    pub host: String,
    pub port: u16,
}

impl Address {
    /// `user@host`, `user@host:port` or `user@[ipv6]:port`.
    pub fn read(text: &str) -> Option<Address> {
        let (user, place) = text.split_once('@')?;
        let (host, port) = match place.strip_prefix('[').and_then(|p| p.split_once(']')) {
            Some((host, "")) => (host, None),
            Some((host, rest)) => (host, Some(rest.strip_prefix(':')?)),
            None if place.parse::<Ipv6Addr>().is_ok() => (place, None),
            None => match place.split_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (place, None),
            },
        };
        let named = host.len() <= 253
            && !host.starts_with(['-', '.'])
            && host
                .split('.')
                .all(|label| label.is_empty() || valid(label));
        let known = match place.starts_with('[') || host.contains(':') {
            true => host.parse::<Ipv6Addr>().is_ok(),
            false => !host.is_empty() && named,
        };
        let port = port.map_or(Some(PORT), |port| {
            port.parse().ok().filter(|port| *port > 0)
        })?;
        (user.len() <= 32 && valid(user) && known).then(|| Address {
            user: user.to_owned(),
            host: host.to_ascii_lowercase(),
            port,
        })
    }

    /// What `ssh` is given to reach it, its port apart.
    pub fn target(&self) -> String {
        format!("{}@{}", self.user, self.host)
    }

    /// The host as git and a person write it before a `:`.
    pub fn bracketed(&self) -> String {
        match self.host.contains(':') {
            true => format!("[{}]", self.host),
            false => self.host.clone(),
        }
    }

    /// Its name in a `known_hosts` file.
    pub fn known_as(&self) -> String {
        match self.port {
            PORT => self.host.clone(),
            port => format!("[{}]:{port}", self.host),
        }
    }

    /// What Mesa calls it when the person gives no name.
    pub fn name(&self) -> &str {
        let first = self.host.split('.').next().unwrap_or_default();
        let number = self.host.contains(':') || self.host.parse::<Ipv4Addr>().is_ok();
        match number || !valid(first) {
            true => "my-machine",
            false => first,
        }
    }
}

impl std::fmt::Display for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}@{}", self.user, self.bracketed())?;
        match self.port {
            PORT => Ok(()),
            port => write!(f, ":{port}"),
        }
    }
}

/// What a person types to name a machine: `user@address`, that after `ssh` with or without `-p`, or a name
/// of their SSH config.
pub fn typed(text: &str) -> Result<Way, Failure> {
    let wrong = |why: &str| Err(Failure::usage(why));
    let whole = "Write it as user@address, for example ubuntu@203.0.113.10.";
    let mut words = text.split_whitespace().peekable();
    words.next_if_eq(&"ssh");
    let (mut to, mut port) = (None, None);
    while let Some(word) = words.next() {
        if let Some(given) = word.strip_prefix("-p") {
            let given = match given {
                "" => words.next().unwrap_or_default(),
                given => given,
            };
            let Some(given) = given.parse::<u16>().ok().filter(|port| *port > 0) else {
                return wrong(
                    "The port after -p is a number, for example ssh -p 2222 ubuntu@203.0.113.10.",
                );
            };
            port = Some(given);
        } else if word.starts_with('-') {
            return wrong(
                "Mesa takes user@address and a port. Put anything else in your SSH config, and give its name there.",
            );
        } else if to.replace(word).is_some() {
            return wrong(whole);
        }
    }
    let Some(to) = to else {
        return wrong("Write the address first, for example ubuntu@203.0.113.10.");
    };
    if let Some(mut address) = Address::read(to) {
        address.port = port.unwrap_or(address.port);
        return Ok(Way::Own(address));
    }
    let number = to.parse::<std::net::IpAddr>().is_ok();
    match port.is_none() && !number && valid(to) {
        true => Ok(Way::Alias(to.to_owned())),
        false => wrong(whole),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_reads_as_people_write_it() {
        for (text, shown) in [
            ("tide@203.0.113.10", "tide@203.0.113.10"),
            ("ssh tide@Tide.Example", "tide@tide.example"),
            ("ssh -p 2222 tide@tide.example", "tide@tide.example:2222"),
            ("ssh tide@tide.example -p2222", "tide@tide.example:2222"),
            ("tide@tide.example:2222", "tide@tide.example:2222"),
            ("tide@2001:db8::1", "tide@[2001:db8::1]"),
            ("tide@[2001:db8::1]:2222", "tide@[2001:db8::1]:2222"),
        ] {
            let Ok(Way::Own(address)) = typed(text) else {
                panic!("{text}");
            };
            assert_eq!(address.to_string(), shown);
            assert_eq!(Address::read(shown), Some(address));
        }
        assert_eq!(
            typed(" ssh tide-pool ").ok(),
            Some(Way::Alias("tide-pool".into()))
        );
    }

    #[test]
    fn nothing_ssh_or_a_shell_would_read_is_an_address() {
        for bad in [
            "",
            "ssh",
            "203.0.113.10",
            "@tide",
            "tide@",
            "tide@-oProxyCommand=x",
            "-oProxyCommand=x@tide",
            "tide@tide example",
            "tide@tide;id",
            "tide@$(id)",
            "tide@tide:0",
            "tide@tide:x",
            "tide@[tide]",
            "tide@a@b",
            "tide@tide/x",
            "ssh -J gate tide@tide",
            "ssh -p x tide@tide",
            "-p 2222 tide-pool",
        ] {
            assert!(typed(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_machine_of_a_number_gets_a_plain_name() {
        let name = |text: &str| Address::read(text).unwrap().name().to_owned();
        assert_eq!(name("a@203.0.113.10"), "my-machine");
        assert_eq!(name("a@2001:db8::1"), "my-machine");
        assert_eq!(name("a@tide.example"), "tide");
    }
}
