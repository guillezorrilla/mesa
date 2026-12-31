//! Connection material belongs to one confirmed origin, never to the saved definition.
use super::{Resolved, endpoint};
use crate::api::{Settings, model::token, protocol::Access};
use crate::shared::net::http::quoted;
use serde::Deserialize;

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Connection {
    pub origin: Option<String>,
    pub credentials: Option<super::auth::Credentials>,
    proxy: Option<String>,
    private_ca: Option<String>,
    client_cert: Option<String>,
    unix_socket: Option<String>,
    #[serde(default)]
    pub cookies: Vec<Cookie>,
    /// From the workspace's jar or the run's own. Never part of the input.
    #[serde(skip)]
    pub(in crate::api) kept: Vec<crate::api::kept::jar::Kept>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cookie {
    pub key: String,
    pub value: String,
    pub path: String,
    pub enabled: bool,
}

/// Whether a cookie set for `prefix` goes with a request to `path`.
pub(in crate::api) fn path_matches(prefix: &str, path: &str) -> bool {
    path.strip_prefix(prefix)
        .is_some_and(|rest| rest.is_empty() || prefix.ends_with('/') || rest.starts_with('/'))
}

/// The file curl or a client reads itself. Mesa never keeps its content.
pub(in crate::api) fn certificate_path(path: &str) -> Result<&str, &'static str> {
    if !path.starts_with('/') || path.contains([':', '\\']) || path.chars().any(char::is_control) {
        return Err("Use verified HTTPS and an absolute certificate path for this send.");
    }
    Ok(path)
}

impl Connection {
    /// Confirms where private values may go, and supplies nothing else.
    pub(in crate::api) fn to(origin: String) -> Self {
        Self {
            origin: Some(origin),
            ..Default::default()
        }
    }

    /// Paths a workspace keeps for this origin, where this send names none.
    pub(in crate::api) fn certificates(&mut self, ca: Option<&String>, cert: Option<&String>) {
        self.private_ca = self.private_ca.take().or_else(|| ca.cloned());
        self.client_cert = self.client_cert.take().or_else(|| cert.cloned());
    }

    pub(in crate::api) fn protocol_access(&self) -> Result<Access<'_>, &'static str> {
        let login = self.credentials.as_ref().map(|c| c.login());
        if matches!(login, Some(None))
            || self.proxy.is_some()
            || self.client_cert.is_some()
            || self.unix_socket.is_some()
            || !self.cookies.is_empty()
        {
            return Err(
                "Use an HTTP request for cookies, a proxy, a client certificate or a signed sign-in.",
            );
        }
        Ok(Access {
            origin: self.origin.as_deref(),
            login: login.flatten(),
            ca: self.private_ca.as_deref(),
        })
    }

    pub(super) fn apply(
        &self,
        hop: &mut Resolved<'_>,
        settings: &Settings,
        private: bool,
    ) -> Result<(), String> {
        let origin = hop.url.origin().ascii_serialization();
        if (private
            || settings.cookies
            || settings.proxy
            || settings.private_ca
            || settings.client_cert
            || settings.unix_socket
            || self.origin.is_some())
            && self.origin.as_deref() != Some(&origin)
        {
            return Err(super::CONFIRM_ORIGIN.into());
        }
        let config = &mut hop.options;
        if settings.proxy {
            let invalid = "Use an HTTP proxy origin without credentials for an HTTPS request.";
            let proxy =
                endpoint(self.proxy.as_deref().ok_or(invalid)?, None).map_err(|_| invalid)?;
            if proxy.scheme() != "http"
                || proxy.path() != "/"
                || proxy.query().is_some()
                || proxy.fragment().is_some()
                || hop.url.scheme() != "https"
            {
                return Err(invalid.into());
            }
            config.push_str(&format!(
                "proxy = {}\nsuppress-connect-headers\n",
                quoted(proxy.as_str())
            ));
        }
        for (enabled, path, option) in [
            (settings.private_ca, &self.private_ca, "cacert"),
            (settings.client_cert, &self.client_cert, "cert"),
        ] {
            if !enabled {
                continue;
            }
            let invalid = "Use verified HTTPS and an absolute certificate path for this send.";
            let path = path.as_deref().ok_or(invalid)?;
            if !settings.verify_tls || hop.url.scheme() != "https" {
                return Err(invalid.into());
            }
            let path = certificate_path(path)?;
            config.push_str(&format!("{option} = {}\n", quoted(path)));
        }
        if settings.unix_socket {
            let invalid = "Use the absolute path of a Unix domain socket on This Mac and no proxy.";
            let path = self.unix_socket.as_deref().ok_or(invalid)?;
            // The kernel's own limit. A longer path would reach another socket or none.
            if settings.proxy
                || !path.starts_with('/')
                || path.len() > 103
                || path.chars().any(char::is_control)
            {
                return Err(invalid.into());
            }
            config.push_str(&format!("unix-socket = {}\n", quoted(path)));
        }
        if settings.cookies {
            let mut names = std::collections::HashSet::new();
            if self.cookies.len() > 128
                || self
                    .cookies
                    .iter()
                    .map(|row| row.key.len() + row.value.len())
                    .sum::<usize>()
                    > 8192
            {
                return Err("Limit cookies to 128 entries and 8 KiB per send.".into());
            }
            for cookie in self.cookies.iter().filter(|row| row.enabled) {
                if !token(&cookie.key)
                    || !names.insert(&cookie.key)
                    || cookie.value.contains(';')
                    || cookie.value.chars().any(char::is_control)
                    || !cookie.path.starts_with('/')
                {
                    return Err(
                        "Use distinct cookie names, single values and paths starting with /."
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }

    pub(in crate::api) fn cookies_for(&self, path: &str) -> impl Iterator<Item = &Cookie> {
        self.cookies
            .iter()
            .filter(move |row| row.enabled && path_matches(&row.path, path))
    }
}
