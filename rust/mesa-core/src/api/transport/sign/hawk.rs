//! Hawk header authentication, with its optional payload hash.
use super::{INVALID, Moment, Place, Resolved, Signed, UPLOAD, attribute, identifier, keys, media};
use crate::api::transport::auth::valid;
use ring::{digest, hmac};
use serde::Deserialize;
use url::Position;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Hawk {
    hawk_id: String,
    hawk_key: String,
    /// sha256 or sha1. sha256 when empty.
    #[serde(default)]
    algorithm: String,
    #[serde(default)]
    nonce: String,
    #[serde(default)]
    timestamp: String,
    #[serde(default)]
    ext: String,
    #[serde(default)]
    app: String,
    #[serde(default)]
    dlg: String,
    #[serde(default)]
    payload_hash: bool,
}

impl Hawk {
    pub(super) fn sign(&self, hop: &Resolved<'_>, moment: &Moment) -> Result<Signed, &'static str> {
        let Self {
            hawk_id,
            hawk_key,
            ext,
            app,
            dlg,
            ..
        } = self;
        if !identifier(hawk_id)
            || !valid(hawk_key)
            || ![ext, app, dlg].iter().all(|v| attribute(v))
            || app.is_empty() && !dlg.is_empty()
        {
            return Err(INVALID);
        }
        let (mac, digest) = match self.algorithm.as_str() {
            "" | "sha256" => (hmac::HMAC_SHA256, &digest::SHA256),
            "sha1" => (
                hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
                &digest::SHA1_FOR_LEGACY_USE_ONLY,
            ),
            _ => return Err("Choose SHA-256 or SHA-1 for Hawk."),
        };
        let (time, nonce) = moment.or(&self.timestamp, &self.nonce)?;
        let hash = if self.payload_hash {
            if hop.upload.is_some() {
                return Err(UPLOAD);
            }
            let text = format!("hawk.1.payload\n{}\n{}\n", media(hop), hop.body);
            keys::hash(digest, text.as_bytes())
        } else {
            String::new()
        };
        let url = &hop.url;
        let host = url.host_str().ok_or(INVALID)?;
        let port = url.port_or_known_default().ok_or(INVALID)?;
        let resource = &url[Position::BeforePath..Position::AfterQuery];
        let mut text = format!(
            "hawk.1.header\n{time}\n{nonce}\n{}\n{resource}\n{host}\n{port}\n{hash}\n{ext}\n",
            hop.method
        );
        if !app.is_empty() {
            text.push_str(&format!("{app}\n{dlg}\n"));
        }
        let mac = keys::mac(mac, hawk_key.as_bytes(), &text);
        let mut header = format!(r#"Hawk id="{hawk_id}", ts="{time}", nonce="{nonce}""#);
        for (key, value) in [
            ("hash", &hash),
            ("ext", ext),
            ("mac", &mac),
            ("app", app),
            ("dlg", dlg),
        ] {
            if !value.is_empty() {
                header.push_str(&format!(r#", {key}="{value}""#));
            }
        }
        Ok(Signed {
            place: Place::Header(header),
            private: vec![hawk_id.clone(), hawk_key.clone(), mac],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::transport::sign::tests::{hop, moment};

    /// The payload example of Hawk's own specification.
    #[test]
    fn a_payload_and_ext_are_signed_as_hawk_documents() {
        let hawk: Hawk = serde_json::from_value(serde_json::json!({
            "hawkId": "dh37fgj492je", "hawkKey": "werxhqb98rpaxn39848xrunpaw3489ruxnpa98w4rxn",
            "algorithm": "sha256", "timestamp": "1353832234", "nonce": "j4h3g2",
            "ext": "some-app-ext-data", "payloadHash": true
        }))
        .unwrap();
        let url = "http://example.com:8000/resource/1?b=1&a=2";
        let hop = hop("POST", url, "text/plain", "Thank you for flying Hawk");
        let Ok(Signed {
            place: Place::Header(header),
            ..
        }) = hawk.sign(&hop, &moment(1))
        else {
            panic!("not signed");
        };
        assert_eq!(
            header,
            r#"Hawk id="dh37fgj492je", ts="1353832234", nonce="j4h3g2", hash="Yi9LfIIFRtBEPt74PVmbTF/xVAwPn7ub15ePICfgnuY=", ext="some-app-ext-data", mac="aSe1DERmZuRl3pI36/9BdZmnErTw3sNzOOAUlfeKjVw=""#
        );
    }
}
