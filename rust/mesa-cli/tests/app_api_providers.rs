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
    crate::common::http::exchange_curl(&live);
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
            json!({"signingKey":SECRET,"payload":"{\"iss\":\"invented-id\"}"}),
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

/// What each option changes on the wire, as a server would check it.
#[test]
fn api_authorization_options_reach_the_request() {
    let live = Live::new();
    let origin = crate::common::http::serve(&live, |request| {
        let auth = request.header("authorization").unwrap_or_default();
        let target = request.line.split(' ').nth(1)?.to_owned();
        let body = String::from_utf8(request.body.clone()).ok()?;
        let form = |text: &str, key: &str| {
            let mut pairs = text.split(['&', '?']);
            pairs.any(|pair| pair.starts_with(&format!("{key}=")))
        };
        let ok = match target.split('?').next()? {
            "/jwt" => {
                let token = target.split_once("jwt=")?.1;
                let head = BASE64URL_NOPAD
                    .decode(token.split('.').next()?.as_bytes())
                    .ok()?;
                let head: serde_json::Value = serde_json::from_slice(&head).ok()?;
                auth.is_empty() && head["alg"] == "HS512" && head["kid"] == "k1"
            }
            "/oauth1" => {
                auth.is_empty() && body.starts_with("a=1&") && form(&body, "oauth_signature")
            }
            "/oauth2" => auth == "Token invented-access",
            "/oauth2-url" => auth.is_empty() && form(&target, "access_token"),
            "/hawk" => auth.contains(r#"hash=""#) && auth.contains(r#"app="reef""#),
            // The redirect keeps the query, and the next hop is signed again.
            "/moved" => {
                let query = target.split_once('?')?.1;
                let location = format!("Location: /signed?{query}\r\n");
                return Some((307, location, vec![]));
            }
            "/signed" => target.matches("oauth_signature=").count() == 1 && form(&target, "x"),
            "/aws" => auth.is_empty() && form(&target, "X-Amz-Signature") && form(&target, "x"),
            _ => false,
        };
        Some((
            if ok { 200 } else { 403 },
            String::new(),
            b"localhost 1.0".to_vec(),
        ))
    });
    crate::common::http::exchange_curl(&live);
    let form = json!([{"key":"Content-Type","value":"application/x-www-form-urlencoded",
        "enabled":true,"description":""}]);
    for (scheme, path, body, credentials) in [
        (
            "jwt",
            "jwt",
            "",
            json!({"algorithm":"HS512","signingKey":SECRET,"payload":"{}",
                "headers":"{\"kid\":\"k1\"}","query":"jwt"}),
        ),
        (
            "oauth1",
            "oauth1",
            "a=1",
            json!({"consumerKey":"invented-id","consumerSecret":SECRET,
                "signatureMethod":"HMAC-SHA256","query":true}),
        ),
        (
            "oauth1",
            "moved?x=1",
            "",
            json!({"consumerKey":"invented-id","consumerSecret":SECRET,"query":true}),
        ),
        (
            "oauth2",
            "oauth2",
            "",
            json!({"accessToken":"invented-access","headerPrefix":"Token"}),
        ),
        (
            "oauth2",
            "oauth2-url",
            "",
            json!({"accessToken":"invented-access","query":true}),
        ),
        (
            "hawk",
            "hawk",
            "a=1",
            json!({"hawkId":"invented-id","hawkKey":SECRET,"app":"reef","payloadHash":true}),
        ),
        (
            "awsSigV4",
            "aws?x=1",
            "",
            json!({"accessKey":"invented-id","secretKey":SECRET,"region":"us-east-1",
                "service":"execute-api","query":true}),
        ),
    ] {
        let input = json!({
            "request":{"id":"r","name":"Check","folder":"","description":"","method":"POST",
                "url":format!("{origin}/{path}"),"headers":form,"body":body,"auth":scheme,
                "settings":{"timeoutMs":5000,"followRedirects":true,"maxRedirects":1,
                    "verifyTls":true,"httpVersion":"Auto"}},
            "variables":[], "connection":{"origin":origin,"credentials":credentials}
        });
        let (_, out, _) = live.run(&["api", "send", "--json"], &input.to_string(), &[]);
        let reply: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(reply["data"]["status"], 200, "{path}: {out}");
        assert_eq!(reply["data"]["body"], "localhost 1.0", "{path}");
        assert!(!out.contains(SECRET), "{path}");
    }
}

/// The browser comes back with a code, which Mesa trades for a token without keeping either.
#[test]
fn api_token_signs_in_and_reports_a_refusal() {
    let live = Live::new();
    let origin = crate::common::http::serve(&live, |request| {
        let body = String::from_utf8(request.body.clone()).ok()?;
        let has = |pair: &str| body.split('&').any(|own| own == pair);
        let good = has("grant_type=authorization_code")
            && has("code=invented-code")
            && body.contains("code_verifier=")
            && has("client_id=reef");
        let basic = request
            .header("authorization")
            .is_some_and(|a| a.starts_with("Basic "));
        let (status, answer) = if good {
            (
                200,
                json!({"access_token":"invented-access","token_type":"bearer","expires_in":"60"}),
            )
        } else if basic && has("grant_type=client_credentials") && has("scope=read") {
            (
                200,
                json!({"access_token":"invented-client","token_type":"bearer","error":null}),
            )
        } else {
            (
                400,
                json!({"error":"invalid_grant","error_description":"Wrong password"}),
            )
        };
        Some((status, String::new(), answer.to_string().into_bytes()))
    });
    crate::common::http::exchange_curl(&live);
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let free = port.local_addr().unwrap().port();
    drop(port);
    let back = format!("http://127.0.0.1:{free}/callback");
    // Stands in for the browser: the provider sends it straight back with the state it was given.
    live.tool(
        "open",
        &format!(
            r#"state=${{1#*state=}}; state=${{state%%&*}}
/usr/bin/curl -s --max-time 1 --noproxy '*' "{back}?code=invented-code&state=$state" >/dev/null || true"#
        ),
    );
    let ask = |input: serde_json::Value| {
        let (_, out, _) = live.run(&["api", "token", "--json"], &input.to_string(), &[]);
        serde_json::from_str::<serde_json::Value>(&out).unwrap()
    };
    let token = format!("{origin}/token");
    let signed = ask(
        json!({"grant":"authorizationCode","authorizeUrl":format!("{origin}/authorize"),
        "tokenUrl":token,"clientId":"reef","callback":back,"pkce":true}),
    );
    assert_eq!(signed["data"]["accessToken"], "invented-access", "{signed}");
    assert_eq!(signed["data"]["expiresIn"], 60);
    let client = ask(
        json!({"grant":"clientCredentials","tokenUrl":token,"clientId":"reef",
        "clientSecret":SECRET,"scope":"read"}),
    );
    assert_eq!(client["data"]["accessToken"], "invented-client", "{client}");
    let refused = ask(
        json!({"grant":"password","tokenUrl":token,"clientId":"reef",
        "username":"kelp","password":"no"}),
    );
    let said = refused["error"]["message"].as_str().unwrap();
    assert_eq!(said, "The provider refused: invalid_grant. Wrong password");
    let plain = ask(
        json!({"grant":"clientCredentials","tokenUrl":"http://example.invalid/token",
        "clientId":"reef"}),
    );
    assert!(
        plain["error"]["message"]
            .as_str()
            .unwrap()
            .contains("HTTPS")
    );
}
