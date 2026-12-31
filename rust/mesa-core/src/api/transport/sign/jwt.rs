//! A JSON Web Token signed from the payload the person wrote.
use super::{Place, Signed, keys, token};
use data_encoding::BASE64URL_NOPAD;
use serde::Deserialize;
use serde_json::{Map, Value};

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Jwt {
    /// HS, RS, PS or ES with its size. HS256 when empty.
    #[serde(default)]
    algorithm: String,
    /// The secret, or a private key.
    signing_key: String,
    #[serde(default)]
    key_base64: bool,
    /// The claims as JSON, signed as they are.
    payload: String,
    #[serde(default)]
    headers: String,
    header_prefix: Option<String>,
    /// The query parameter that carries the token instead of the header.
    #[serde(default)]
    query: String,
}

pub(super) fn object(
    text: &str,
    problem: &'static str,
) -> Result<Map<String, Value>, &'static str> {
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    serde_json::from_str(text).map_err(|_| problem)
}

pub(super) fn signed(
    algorithm: &str,
    key: &str,
    base64: bool,
    mut header: Map<String, Value>,
    claims: Map<String, Value>,
) -> Result<String, &'static str> {
    header.insert("alg".into(), algorithm.into());
    header.entry("typ").or_insert("JWT".into());
    let part = |map| BASE64URL_NOPAD.encode(Value::Object(map).to_string().as_bytes());
    let text = format!("{}.{}", part(header), part(claims));
    let signature = keys::token(algorithm, key, base64, text.as_bytes())?;
    Ok(format!("{text}.{}", BASE64URL_NOPAD.encode(&signature)))
}

impl Jwt {
    pub(super) fn sign(&self) -> Result<Signed, &'static str> {
        let algorithm = match self.algorithm.as_str() {
            "" => "HS256",
            algorithm => algorithm,
        };
        let header = object(&self.headers, "Write the JWT headers as a JSON object.")?;
        let claims = object(&self.payload, "Write the JWT payload as a JSON object.")?;
        let jwt = signed(
            algorithm,
            &self.signing_key,
            self.key_base64,
            header,
            claims,
        )?;
        let prefix = self.header_prefix.as_deref().unwrap_or("Bearer");
        let place: Place = token(prefix, &jwt, &self.query)?;
        Ok(Signed {
            place,
            private: vec![self.signing_key.clone(), jwt],
        })
    }
}
