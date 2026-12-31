//! Akamai EdgeGrid signing.
use super::{INVALID, Moment, Place, Resolved, Signed, UPLOAD, identifier, keys};
use crate::api::transport::auth::valid;
use crate::shared::state;
use ring::{digest, hmac};
use serde::Deserialize;
use url::Position;

/// What Akamai hashes of a body unless a client is told otherwise.
const MAX_BODY: usize = 131_072;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct EdgeGrid {
    client_token: String,
    client_secret: String,
    access_token: String,
    #[serde(default)]
    nonce: String,
    /// As Akamai writes it: 20261231T10:00:00+0000.
    #[serde(default)]
    timestamp: String,
    /// Header names, separated by commas.
    #[serde(default)]
    headers_to_sign: String,
    max_body: Option<usize>,
}

impl EdgeGrid {
    pub(super) fn sign(&self, hop: &Resolved<'_>, moment: &Moment) -> Result<Signed, &'static str> {
        let Self {
            client_token,
            client_secret,
            access_token,
            ..
        } = self;
        if !identifier(client_token) || !identifier(access_token) || !valid(client_secret) {
            return Err(INVALID);
        }
        let time = match self.timestamp.as_str() {
            "" => format!("{}+0000", state::iso(moment.ms)[..19].replace('-', "")),
            typed if typed.len() == 22 && typed.ends_with("+0000") && identifier(&typed[..17]) => {
                typed.to_owned()
            }
            _ => return Err("Write the EdgeGrid timestamp as 20261231T10:00:00+0000."),
        };
        let (_, nonce) = moment.or("", &self.nonce)?;
        let mut headers = Vec::new();
        for name in self
            .headers_to_sign
            .split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty())
        {
            let sent = hop
                .headers
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(name));
            let (_, value) = sent.ok_or("A header to sign is not in this request.")?;
            let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
            headers.push(format!("{}:{value}", name.to_ascii_lowercase()));
        }
        let hash = if hop.method != "POST" {
            String::new()
        } else if hop.upload.is_some() {
            return Err(UPLOAD);
        } else if hop.body.is_empty() {
            String::new()
        } else {
            let end = hop.body.len().min(self.max_body.unwrap_or(MAX_BODY));
            keys::hash(&digest::SHA256, &hop.body.as_bytes()[..end])
        };
        let url = &hop.url;
        let prefix = format!(
            "EG1-HMAC-SHA256 client_token={client_token};access_token={access_token};timestamp={time};nonce={nonce};"
        );
        let text = [
            hop.method,
            url.scheme(),
            &url[Position::BeforeHost..Position::AfterPort],
            &url[Position::BeforePath..Position::AfterQuery],
            &headers.join("\t"),
            &hash,
            &prefix,
        ]
        .join("\t");
        let mac = |key: &str, text: &str| keys::mac(hmac::HMAC_SHA256, key.as_bytes(), text);
        let signature = mac(&mac(client_secret, &time), &text);
        Ok(Signed {
            place: Place::Header(format!("{prefix}signature={signature}")),
            private: vec![
                client_token.clone(),
                client_secret.clone(),
                access_token.clone(),
                signature,
            ],
        })
    }
}
