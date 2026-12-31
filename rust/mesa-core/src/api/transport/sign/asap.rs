//! Atlassian's service-to-service token: a short JWT with fixed claims.
use super::{INVALID, Moment, Signed, jwt, token};
use crate::api::transport::auth::valid;
use serde::Deserialize;
use serde_json::{Map, json};

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Asap {
    /// RS, PS or ES with its size. RS256 when empty.
    #[serde(default)]
    algorithm: String,
    issuer: String,
    audience: String,
    key_id: String,
    private_key: String,
    #[serde(default)]
    subject: String,
    /// More claims as JSON. They cannot replace the ones above.
    #[serde(default)]
    claims: String,
    /// Seconds until it expires, up to an hour. 60 when absent.
    expires: Option<i64>,
}

impl Asap {
    pub(super) fn sign(&self, moment: &Moment) -> Result<Signed, &'static str> {
        let algorithm = match self.algorithm.as_str() {
            "" => "RS256",
            shared if shared.starts_with("HS") => {
                return Err("ASAP needs a private key algorithm.");
            }
            algorithm => algorithm,
        };
        if ![&self.issuer, &self.audience, &self.key_id]
            .iter()
            .all(|v| valid(v))
            || !(self.subject.is_empty() || valid(&self.subject))
        {
            return Err(INVALID);
        }
        let expires = self.expires.unwrap_or(60);
        if !(1..=3600).contains(&expires) {
            return Err("An ASAP token can last from 1 to 3600 seconds.");
        }
        let mut claims = jwt::object(
            &self.claims,
            "Write the additional claims as a JSON object.",
        )?;
        let now = moment.seconds();
        claims.insert("iss".into(), json!(self.issuer));
        claims.insert("aud".into(), json!(self.audience));
        claims.insert("iat".into(), json!(now));
        claims.insert("exp".into(), json!(now + expires));
        claims.insert("jti".into(), json!(moment.nonce));
        if !self.subject.is_empty() {
            claims.insert("sub".into(), json!(self.subject));
        }
        let header = Map::from_iter([("kid".to_owned(), json!(self.key_id))]);
        let made = jwt::signed(algorithm, &self.private_key, false, header, claims)?;
        Ok(Signed {
            place: token("Bearer", &made, "")?,
            private: vec![
                self.issuer.clone(),
                self.audience.clone(),
                self.key_id.clone(),
                self.private_key.clone(),
                made,
            ],
        })
    }
}
