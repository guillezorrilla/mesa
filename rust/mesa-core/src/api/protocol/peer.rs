//! Where a client may connect, and how. A loopback IP needs no question. Any other host, a sign-in or a
//! private CA is confirmed for that send, and nothing private leaves This Mac without TLS.
use super::timed_socket::TimedSocket;
use super::{CONFIRM_ORIGIN, Resolved};
use crate::api::transport::{TLS, certificate_path};
use rustls::pki_types::{CertificateDer, ServerName, pem::PemObject};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io::{self, Read, Write};
use std::net::{IpAddr, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

/// What one send adds to the saved request.
#[derive(Clone, Copy, Default)]
pub(in crate::api) struct Access<'a> {
    pub origin: Option<&'a str>,
    pub login: Option<(&'a str, &'a str)>,
    pub ca: Option<&'a str>,
}

pub(super) struct Peer<'a> {
    pub host: String,
    pub port: u16,
    pub tls: bool,
    pub login: Option<(&'a str, &'a str)>,
    pub ca: Option<&'a str>,
}

impl<'a> Peer<'a> {
    pub fn check(
        request: &mut Resolved<'_>,
        access: Access<'a>,
        private: bool,
    ) -> Result<Self, String> {
        let url = &request.url;
        let scheme = url.scheme();
        let broker = matches!(scheme, "mqtt" | "mqtts" | "kafka" | "kafkas");
        if broker
            && (!matches!(url.path(), "" | "/")
                || url.query().is_some()
                || !request.headers.is_empty())
        {
            return Err("Use a broker address without a path, query or headers.".into());
        }
        let host = url
            .host_str()
            .ok_or("Enter the host to connect to.")?
            .trim_matches(['[', ']'])
            .to_owned();
        let loopback = host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
        let port = url.port_or_known_default().unwrap_or(match scheme {
            "kafka" | "kafkas" => 9092,
            "mqtts" => 8883,
            "postgres" => 5432,
            _ => 1883,
        });
        let tls = matches!(scheme, "https" | "wss" | "mqtts" | "kafkas")
            || scheme == "postgres"
                && (!loopback
                    || url
                        .query_pairs()
                        .any(|(key, value)| key == "sslmode" && value == "require"));
        if access.ca.is_some() && !tls {
            return Err("Use TLS with a private CA.".into());
        }
        let private = private || access.login.is_some();
        if private && !loopback && !tls {
            return Err(
                "Use TLS to send private values to another machine. Nothing was sent.".into(),
            );
        }
        if private || !loopback || access.ca.is_some() || access.origin.is_some() {
            let actual = if broker || scheme == "postgres" {
                url[..url::Position::BeforePath].to_owned()
            } else {
                url.origin().ascii_serialization()
            };
            if access.origin != Some(actual.as_str()) {
                return Err(CONFIRM_ORIGIN.into());
            }
        }
        if request.body.len() > 1 << 20 {
            return Err("Use a request up to 1 MiB.".into());
        }
        crate::profile::managed::current().map_err(|_| "Check the managed configuration.")?;
        if let Some(path) = access.ca {
            request.trust(path)?;
        }
        Ok(Self {
            host,
            port,
            tls,
            login: access.login,
            ca: access.ca,
        })
    }

    pub fn config(&self) -> Result<ClientConfig, String> {
        let mut roots = RootCertStore::empty();
        if let Some(path) = self.ca {
            const INVALID: &str = "Cannot read the private CA file. Use PEM certificates.";
            for cert in
                CertificateDer::pem_file_iter(certificate_path(path)?).map_err(|_| INVALID)?
            {
                roots.add(cert.map_err(|_| INVALID)?).map_err(|_| INVALID)?;
            }
            if roots.is_empty() {
                return Err(INVALID.into());
            }
        } else {
            roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        }
        Ok(
            ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_safe_default_protocol_versions()
                .map_err(|_| TLS)?
                .with_root_certificates(roots)
                .with_no_client_auth(),
        )
    }

    /// One deadline covers the lookup's addresses, the handshake and the whole session.
    pub fn connect(&self, limit: Duration, failed: &str) -> Result<Stream, String> {
        let mut addresses = (self.host.as_str(), self.port)
            .to_socket_addrs()
            .map_err(|_| failed)?;
        let mut socket = addresses
            .find_map(|addr| TimedSocket::connect(addr, limit).ok())
            .ok_or(failed)?;
        if !self.tls {
            return Ok(Stream::Plain(socket));
        }
        let name = ServerName::try_from(self.host.clone()).map_err(|_| TLS)?;
        let mut tls = ClientConnection::new(Arc::new(self.config()?), name).map_err(|_| TLS)?;
        while tls.is_handshaking() {
            tls.complete_io(&mut socket).map_err(|_| TLS)?;
        }
        Ok(Stream::Tls(Box::new(StreamOwned::new(tls, socket))))
    }
}

/// A plain or verified TLS connection to an address someone approved.
pub(in crate::api) fn connect(
    url: &url::Url,
    ca: Option<&str>,
    limit: Duration,
    failed: &str,
) -> Result<impl Read + Write + use<>, String> {
    let peer = Peer {
        host: url
            .host_str()
            .ok_or(failed)?
            .trim_matches(['[', ']'])
            .to_owned(),
        port: url.port_or_known_default().ok_or(failed)?,
        tls: url.scheme() == "https",
        login: None,
        ca,
    };
    peer.connect(limit, failed)
}

pub(super) enum Stream {
    Plain(TimedSocket),
    Tls(Box<StreamOwned<ClientConnection, TimedSocket>>),
}

impl Stream {
    /// Return from a quiet read soon, to look for a message to send.
    pub fn poll(&mut self) {
        match self {
            Self::Plain(socket) => socket.polling = true,
            Self::Tls(stream) => stream.sock.polling = true,
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(socket) => socket.read(buf),
            Self::Tls(stream) => stream.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(socket) => socket.write(buf),
            Self::Tls(stream) => stream.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(socket) => socket.flush(),
            Self::Tls(stream) => stream.flush(),
        }
    }
}
