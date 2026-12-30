//! Verify the request at the receiving origin, independently of the Studio signer.
use crate::common::{
    Live,
    http::Request,
    identity::{encode, field},
    touch::base64,
};
use data_encoding::{BASE64, BASE64URL_NOPAD};
use ring::{
    hmac,
    rsa::KeyPair,
    signature::{RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey},
};
use serde_json::json;

const SECRET: &str = "invented-signing-secret-for-local-test-only";

fn param<'a>(header: &'a str, key: &str) -> Option<&'a str> {
    header.split_once(key)?.1.split_once('"').map(|p| p.0)
}

fn oauth1(auth: &str, host: &str) -> Option<bool> {
    let nonce = param(auth, "oauth_nonce=\"")?;
    let time = param(auth, "oauth_timestamp=\"")?;
    let signature = param(auth, "oauth_signature=\"")?;
    let port = host.strip_prefix("127.0.0.1:")?;
    // Independent expected base for the two sorted tags and the double-escaped consumer key.
    let base = format!(
        "GET&http%3A%2F%2F127.0.0.1%3A{port}%2Foauth1&oauth_consumer_key%3Dconsumer%2520%252Akey%26oauth_nonce%3D{nonce}%26oauth_signature_method%3DHMAC-SHA1%26oauth_timestamp%3D{time}%26oauth_token%3Dinvented-token%26oauth_version%3D1.0%26tag%3Da%2520b%26tag%3Dz"
    );
    let key = hmac::Key::new(
        hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
        format!("{SECRET}&token%2Fsecret").as_bytes(),
    );
    let actual = BASE64
        .decode(field(&format!("sig={signature}"), "sig")?.as_bytes())
        .ok()?;
    Some(hmac::verify(&key, base.as_bytes(), &actual).is_ok())
}

fn edge_grid(auth: &str, host: &str, path: &str) -> Option<bool> {
    let (signed, signature) = auth.split_once("signature=")?;
    let time = signed.split_once(";timestamp=")?.1.split_once(';')?.0;
    let nonce = signed.split_once(";nonce=")?.1.strip_suffix(';')?;
    let expected = format!(
        "EG1-HMAC-SHA256 client_token=invented-client;access_token=invented-access;timestamp={time};nonce={nonce};"
    );
    if expected != signed || !time.ends_with("+0000") || nonce.is_empty() {
        return Some(false);
    }
    let input = ["GET", "http", host, path, "", "", signed].join("\t");
    let secret = hmac::Key::new(hmac::HMAC_SHA256, SECRET.as_bytes());
    let derived = base64(hmac::sign(&secret, time.as_bytes()).as_ref());
    let key = hmac::Key::new(hmac::HMAC_SHA256, derived.as_bytes());
    Some(
        hmac::verify(
            &key,
            input.as_bytes(),
            &BASE64.decode(signature.as_bytes()).ok()?,
        )
        .is_ok(),
    )
}

fn answer(request: Request, key: &KeyPair) -> Option<crate::common::http::Answer> {
    let auth = request.header("authorization")?;
    let host = request.header("host")?;
    let path = request.line.strip_prefix("GET ")?.split_once(' ')?.0;
    let ok = match path {
        "/jwt" => {
            let (message, signature) = auth.strip_prefix("Bearer ")?.rsplit_once('.')?;
            let key = hmac::Key::new(hmac::HMAC_SHA256, SECRET.as_bytes());
            encode(hmac::sign(&key, message.as_bytes()).as_ref()) == signature
        }
        "/oauth2" => auth == "Bearer invented-access",
        "/oauth1?tag=z&tag=a%20b" => {
            oauth1(auth, host)? && param(auth, "oauth_consumer_key=\"")? == "consumer%20%2Akey"
        }
        "/hawk" => {
            let time = param(auth, "ts=\"")?;
            let nonce = param(auth, "nonce=\"")?;
            let port = host.split_once(':')?.1;
            let text =
                format!("hawk.1.header\n{time}\n{nonce}\nGET\n/hawk\n127.0.0.1\n{port}\n\n\n");
            let key = hmac::Key::new(hmac::HMAC_SHA256, SECRET.as_bytes());
            base64(hmac::sign(&key, text.as_bytes()).as_ref()) == param(auth, "mac=\"")?
        }
        "/edgeGrid" if edge_grid(auth, host, path)? => {
            return Some((307, "Location: /final?tag=x\r\n".into(), vec![]));
        }
        "/final?tag=x" => edge_grid(auth, host, path)?,
        "/asap" => {
            let (message, signature) = auth.strip_prefix("Bearer ")?.rsplit_once('.')?;
            let bytes = BASE64URL_NOPAD.decode(signature.as_bytes()).ok()?;
            UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, key.public().as_ref())
                .verify(message.as_bytes(), &bytes)
                .is_ok()
        }
        _ => false,
    };
    let echo = if path.starts_with("/oauth1?") {
        param(auth, "oauth_consumer_key=\"")?
    } else {
        auth
    };
    Some((
        if ok { 200 } else { 403 },
        format!("X-Echo: {echo}\r\n"),
        echo.as_bytes().to_vec(),
    ))
}

#[test]
fn api_exchange_replay_providers() {
    let live = Live::new();
    crate::common::http::exchange_curl(&live);
    let key = std::process::Command::new("openssl")
        .args([
            "genpkey",
            "-algorithm",
            "RSA",
            "-pkeyopt",
            "rsa_keygen_bits:2048",
        ])
        .output()
        .unwrap();
    assert!(key.status.success());
    let der = String::from_utf8(key.stdout)
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with('-'))
        .collect::<String>();
    let key = KeyPair::from_pkcs8(&BASE64.decode(der.as_bytes()).unwrap()).unwrap();
    let origin = crate::common::http::serve(&live, move |request| answer(request, &key));
    let send = |data: &serde_json::Value| {
        let (_, out, err) = live.run(&["api", "send", "--json"], &data.to_string(), &[]);
        for private in [
            "invented-",
            "Bearer ey",
            "oauth_signature=",
            "consumer%20%2Akey",
            "EG1-HMAC",
            der.as_str(),
        ] {
            assert!(!out.contains(private) && !err.contains(private));
        }
        serde_json::from_str::<serde_json::Value>(&out).unwrap()
    };
    for (scheme, credentials) in [
        (
            "jwt",
            json!({"issuer":"invented-id","audience":"invented-app","signingSecret":SECRET}),
        ),
        (
            "asap",
            json!({"issuer":"invented-id","audience":"invented-app","keyId":"invented-id/key","privateKey":der}),
        ),
        (
            "oauth1",
            json!({"consumerKey":"consumer *key","consumerSecret":SECRET,"token":"invented-token","tokenSecret":"token/secret"}),
        ),
        ("oauth2", json!({"accessToken":"invented-access"})),
        ("hawk", json!({"hawkId":"invented-id","hawkKey":SECRET})),
        (
            "edgeGrid",
            json!({"clientToken":"invented-client","clientSecret":SECRET,"accessToken":"invented-access"}),
        ),
    ] {
        let mut input = json!({
            "request":{"id":"r","name":"Check","folder":"A","description":"","method":"GET",
                "url":format!("{origin}/{scheme}"),"headers":[],"body":"","auth":"inherit",
                "settings":{"timeoutMs":5000,"followRedirects":true,"maxRedirects":2,
                    "verifyTls":true,"httpVersion":"Auto"}},
            "variables":[], "authorization":{"A":scheme},
            "connection":{"origin":origin,"credentials":credentials}
        });
        if scheme == "oauth1" {
            input["request"]["url"] = json!(format!("{origin}/oauth1?tag=z&tag=a%20b"));
        }
        let reply = send(&input);
        if scheme == "edgeGrid" {
            assert_eq!(
                reply["data"]["exchange"]["hops"].as_array().unwrap().len(),
                2
            );
        }
        assert_eq!(reply["data"]["status"], 200, "{scheme}");
        assert_eq!(reply["data"]["body"], "[redacted]");
        assert_eq!(reply["data"]["headers"][0]["value"], "[redacted]");
        input["request"]["auth"] = json!(scheme);
        if matches!(scheme, "oauth1" | "hawk" | "edgeGrid") {
            input["request"]["body"] = json!("unsigned");
            assert!(
                send(&input)["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("without a body")
            );
            input["request"]["body"] = json!("");
        }
        if scheme == "oauth2" {
            input["connection"]["origin"] = json!("https://127.0.0.1:1");
            input["request"]["url"] = json!("https://127.0.0.1:1/oauth2");
            input["request"]["settings"]["verifyTls"] = json!(false);
            assert!(
                send(&input)["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("verified HTTPS")
            );
            input["request"]["settings"]["verifyTls"] = json!(true);
            input["request"]["settings"]["tls"] = json!("1.3");
            assert!(
                send(&input)["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("TLS 1.3")
            );
        }
        input["connection"]["credentials"] = serde_json::Value::Null;
        assert_eq!(send(&input)["ok"], false);
    }
}
