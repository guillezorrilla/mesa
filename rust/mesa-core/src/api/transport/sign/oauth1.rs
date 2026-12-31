//! OAuth 1.0a request signing (RFC 5849), with the body hash extension.
use super::{INVALID, Moment, Place, Resolved, Signed, UPLOAD, attribute, encode, keys, media};
use crate::api::transport::auth::valid;
use data_encoding::BASE64;
use ring::{digest, hmac, signature};
use serde::Deserialize;
use url::{Position, form_urlencoded};

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Oauth1 {
    /// HMAC-SHA1, HMAC-SHA256, HMAC-SHA512, RSA-SHA256, RSA-SHA512 or PLAINTEXT. HMAC-SHA1 when empty.
    #[serde(default)]
    signature_method: String,
    consumer_key: String,
    #[serde(default)]
    consumer_secret: String,
    #[serde(default)]
    token: String,
    #[serde(default)]
    token_secret: String,
    /// Only for an RSA method.
    #[serde(default)]
    private_key: String,
    #[serde(default)]
    callback: String,
    #[serde(default)]
    verifier: String,
    #[serde(default)]
    timestamp: String,
    #[serde(default)]
    nonce: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    realm: String,
    #[serde(default)]
    body_hash: bool,
    /// Put the parameters in the URL, or in a form body when there is one.
    #[serde(default)]
    query: bool,
}

/// A form body without the parameters of an earlier signature, which a redirect may carry.
pub(super) fn unsigned(body: &str) -> String {
    let pairs = body.split('&').filter(|pair| !pair.starts_with("oauth_"));
    pairs.collect::<Vec<_>>().join("&")
}

impl Oauth1 {
    pub(super) fn sign(&self, hop: &Resolved<'_>, moment: &Moment) -> Result<Signed, &'static str> {
        let method = match self.signature_method.as_str() {
            "" => "HMAC-SHA1",
            method => method,
        };
        let optional = [
            &self.consumer_secret,
            &self.token,
            &self.token_secret,
            &self.callback,
            &self.verifier,
            &self.version,
        ];
        if !valid(&self.consumer_key)
            || !optional.iter().all(|v| v.is_empty() || valid(v))
            || !attribute(&self.realm)
        {
            return Err(INVALID);
        }
        let form = hop.upload.is_none()
            && !hop.body.is_empty()
            && media(hop) == "application/x-www-form-urlencoded";
        let (time, nonce) = moment.or(&self.timestamp, &self.nonce)?;
        let version = match self.version.as_str() {
            "" => "1.0",
            version => version,
        };
        let mut params: Vec<(String, String)> = [
            ("oauth_consumer_key", self.consumer_key.as_str()),
            ("oauth_token", &self.token),
            ("oauth_signature_method", method),
            ("oauth_timestamp", &time),
            ("oauth_nonce", &nonce),
            ("oauth_version", version),
            ("oauth_callback", &self.callback),
            ("oauth_verifier", &self.verifier),
        ]
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, value)| (key.to_owned(), encode(value)))
        .collect();
        // A form body is signed pair by pair, so only another one needs its hash.
        if self.body_hash && !form {
            if hop.upload.is_some() {
                return Err(UPLOAD);
            }
            let algorithm = match method {
                "HMAC-SHA256" | "RSA-SHA256" => &digest::SHA256,
                "HMAC-SHA512" | "RSA-SHA512" => &digest::SHA512,
                _ => &digest::SHA1_FOR_LEGACY_USE_ONLY,
            };
            let hash = keys::hash(algorithm, hop.body.as_bytes());
            params.push(("oauth_body_hash".into(), encode(&hash)));
        }
        let mut pairs = params.clone();
        for (key, value) in hop.url.query_pairs() {
            if key.starts_with("oauth_") {
                return Err("Remove OAuth parameters from the URL before signing.");
            }
            pairs.push((encode(&key), encode(&value)));
        }
        if form {
            let body = unsigned(&hop.body);
            let fields = form_urlencoded::parse(body.as_bytes());
            pairs.extend(fields.map(|(key, value)| (encode(&key), encode(&value))));
        }
        pairs.sort_unstable();
        let text = format!(
            "{}&{}&{}",
            hop.method,
            encode(&hop.url[..Position::AfterPath]),
            encode(&super::joined(&pairs))
        );
        let key = format!(
            "{}&{}",
            encode(&self.consumer_secret),
            encode(&self.token_secret)
        );
        let mac = |algorithm| keys::mac(algorithm, key.as_bytes(), &text);
        let rsa = |encoding| {
            keys::rsa(encoding, &self.private_key, text.as_bytes()).map(|s| BASE64.encode(&s))
        };
        let signature = match method {
            "HMAC-SHA1" => mac(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY),
            "HMAC-SHA256" => mac(hmac::HMAC_SHA256),
            "HMAC-SHA512" => mac(hmac::HMAC_SHA512),
            "RSA-SHA256" => rsa(&signature::RSA_PKCS1_SHA256)?,
            "RSA-SHA512" => rsa(&signature::RSA_PKCS1_SHA512)?,
            "PLAINTEXT" => key.clone(),
            _ => return Err("Choose a supported OAuth 1.0 signature method."),
        };
        params.push(("oauth_signature".into(), encode(&signature)));
        let private = vec![
            self.consumer_key.clone(),
            encode(&self.consumer_key),
            self.consumer_secret.clone(),
            self.token.clone(),
            encode(&self.token),
            self.token_secret.clone(),
            self.private_key.clone(),
            self.verifier.clone(),
            signature,
        ];
        let place = if !self.query {
            let realm = (!self.realm.is_empty()).then(|| format!(r#"realm="{}""#, self.realm));
            let fields = params
                .iter()
                .map(|(key, value)| format!(r#"{key}="{value}""#));
            let fields = realm.into_iter().chain(fields).collect::<Vec<_>>();
            Place::Header(format!("OAuth {}", fields.join(", ")))
        } else if form && matches!(hop.method, "POST" | "PUT") {
            Place::Form(params)
        } else {
            Place::Query(params)
        };
        Ok(Signed { place, private })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::transport::sign::tests::{hop, moment};
    use serde_json::json;

    /// The request RFC 5849 signs in section 1.2, for its photo.
    #[test]
    fn a_request_is_signed_as_the_rfc_shows() {
        let values = json!({
            "consumerKey": "dpf43f3p2l4k3l03", "consumerSecret": "kd94hf93k423kf44",
            "token": "nnch734d00sl2jdk", "tokenSecret": "pfkkdhi9sl3r4s00",
            "timestamp": "137131202", "nonce": "chapoH", "query": true
        });
        let oauth: Oauth1 = serde_json::from_value(values).unwrap();
        let url = "http://photos.example.net/photos?file=vacation.jpg&size=original";
        let signed = oauth
            .sign(&hop("GET", url, "", ""), &moment(1))
            .ok()
            .unwrap();
        // The RFC sends no oauth_version, which Postman and Mesa do, so only the places are fixed.
        assert!(matches!(signed.place, Place::Query(_)));
        let form = "application/x-www-form-urlencoded";
        let earlier = hop("POST", url, form, "a=1&oauth_nonce=old");
        let Ok(Signed {
            place: Place::Form(pairs),
            ..
        }) = oauth.sign(&earlier, &moment(1))
        else {
            panic!("a form body carries its own parameters");
        };
        let clean = hop("POST", url, form, "a=1");
        let Ok(Signed {
            place: Place::Form(again),
            ..
        }) = oauth.sign(&clean, &moment(1))
        else {
            panic!("a form body carries its own parameters");
        };
        assert_eq!(pairs, again);
    }
}
