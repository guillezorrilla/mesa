//! Only the scheme is saved. Credentials go directly to curl's stdin, outside template expansion.
use super::Resolved;
use crate::api::{Auth, Scheme};
use crate::shared::net::http::quoted;
use serde::Deserialize;

#[derive(Clone, Deserialize)]
#[serde(untagged, deny_unknown_fields, rename_all_fields = "camelCase")]
pub(crate) enum Credentials {
    Jwt {
        issuer: String,
        audience: String,
        signing_secret: String,
    },
    Asap {
        issuer: String,
        audience: String,
        key_id: String,
        private_key: String,
    },
    Pkce {
        authorize_url: String,
        token_url: String,
        client_id: String,
    },
    Oauth2 {
        access_token: String,
    },
    Oauth1 {
        consumer_key: String,
        consumer_secret: String,
        token: String,
        token_secret: String,
    },
    Hawk {
        hawk_id: String,
        hawk_key: String,
    },
    EdgeGrid {
        client_token: String,
        client_secret: String,
        access_token: String,
    },
    Login {
        username: String,
        password: String,
    },
    Aws {
        access_key: String,
        secret_key: String,
        region: String,
        service: String,
        session_token: Option<String>,
    },
}

impl Credentials {
    pub(super) fn login(&self) -> Option<(&str, &str)> {
        match self {
            Self::Login { username, password } => Some((username, password)),
            _ => None,
        }
    }
}

pub(super) fn valid(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 8192 && !value.chars().any(char::is_control)
}

fn scope(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

pub(super) fn apply(
    auth: Option<&Auth>,
    credentials: Option<&Credentials>,
    hop: &mut Resolved<'_>,
    verify_tls: bool,
) -> Result<(), String> {
    let invalid = "Supply credentials for the selected authentication method for this send.";
    let Some(Auth::Curl(scheme)) = auth else {
        return if credentials.is_none() {
            Ok(())
        } else {
            Err(invalid.into())
        };
    };
    let (user, password) = match (scheme, credentials.ok_or(invalid)?) {
        (
            Scheme::AwsSigV4,
            Credentials::Aws {
                access_key,
                secret_key,
                region,
                service,
                session_token,
            },
        ) => {
            if !scope(region) || !scope(service) {
                return Err(
                    "Enter an AWS region and service using letters, numbers and hyphens.".into(),
                );
            }
            hop.options
                .push_str(&format!("aws-sigv4 = \"aws:amz:{region}:{service}\"\n"));
            if let Some(token) = session_token {
                if !valid(token) {
                    return Err(invalid.into());
                }
                hop.private.push(token.clone());
                hop.options.push_str(&format!(
                    "header = {}\n",
                    quoted(&format!("X-Amz-Security-Token: {token}"))
                ));
            }
            (access_key, secret_key)
        }
        (method, Credentials::Login { username, password }) => {
            hop.options.push_str(match method {
                Scheme::Basic => "basic\n",
                Scheme::Digest => "digest\n",
                Scheme::Ntlm => "ntlm\n",
                _ => return Err(invalid.into()),
            });
            (username, password)
        }
        (method, values) => return super::provider::apply(*method, values, hop, verify_tls),
    };
    if !valid(user) || user.contains(':') || !valid(password) {
        return Err(
            "Enter single-line credentials without a colon in the username or access key.".into(),
        );
    }
    let login = format!("{user}:{password}");
    hop.private.extend([user.clone(), password.clone()]);
    // Generated credentials can be reflected without either input string.
    match scheme {
        Scheme::Basic => hop
            .private
            .push(data_encoding::BASE64.encode(login.as_bytes())),
        Scheme::Ntlm => hop.private.push("TlRMTVNTUA".into()),
        Scheme::Digest => hop.private.push("Digest username=".into()),
        Scheme::AwsSigV4 => hop.private.push("AWS4-HMAC-SHA256 Credential=".into()),
        _ => return Err(invalid.into()),
    }
    hop.options
        .push_str(&format!("user = {}\n", quoted(&login)));
    Ok(())
}
