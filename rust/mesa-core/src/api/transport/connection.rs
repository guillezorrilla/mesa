//! Connection material belongs to one confirmed origin, never to the saved definition.
use super::{Resolved, endpoint};
use crate::api::{Settings, model::token};
use crate::shared::net::http::quoted;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Connection {
    pub origin: Option<String>,
    pub credentials: Option<super::auth::Credentials>,
    proxy: Option<String>,
    private_ca: Option<String>,
    client_cert: Option<String>,
    #[serde(default)]
    pub cookies: Vec<Cookie>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cookie {
    pub key: String,
    pub value: String,
    pub path: String,
    pub enabled: bool,
}

impl Connection {
    pub(in crate::api) fn protocol_origin(&self) -> Result<Option<&str>, &'static str> {
        if self.credentials.is_some()
            || self.proxy.is_some()
            || self.private_ca.is_some()
            || self.client_cert.is_some()
            || !self.cookies.is_empty()
        {
            return Err(
                "Use an HTTP request for per-send credentials, cookies or connection settings.",
            );
        }
        Ok(self.origin.as_deref())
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
            if !settings.verify_tls
                || hop.url.scheme() != "https"
                || !path.starts_with('/')
                || path.contains([':', '\\'])
                || path.chars().any(char::is_control)
            {
                return Err(invalid.into());
            }
            config.push_str(&format!("{option} = {}\n", quoted(path)));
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

    pub(super) fn cookies_for(&self, path: &str) -> impl Iterator<Item = &Cookie> {
        self.cookies.iter().filter(move |row| {
            let prefix = &row.path;
            row.enabled
                && path.strip_prefix(prefix).is_some_and(|rest| {
                    rest.is_empty() || prefix.ends_with('/') || rest.starts_with('/')
                })
        })
    }
}
