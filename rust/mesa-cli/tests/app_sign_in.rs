//! Company sign-in (ADR-0046): the checks a token has to pass, against a fake provider with each thing
//! it can answer wrong.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::identity::{CLIENT, Identity, KEPT, Plan, REFRESH, SECRET, TENANT, field, required};
use serde_json::{Value, json};

fn is_kept(live: &Live) -> bool {
    live.home.join(KEPT).exists()
}

/// Signs in with `plan`: the code and the reason of the refusal, and nothing kept.
fn refused(live: &Live, identity: &Identity, plan: Plan) -> (String, String) {
    identity.plan(plan);
    let said = identity.mesa(live, &["sign-in"]);
    assert_eq!(said["ok"], false, "{said}");
    assert!(!is_kept(live), "{said}");
    let error = &said["error"];
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    (text(&error["code"]), text(&error["details"]["reason"]))
}

fn all_refused(live: &Live, identity: &Identity, cases: Vec<(&str, Plan)>) {
    for (reason, plan) in cases {
        let said = refused(live, identity, plan);
        assert_eq!(said, ("sign_in_refused".into(), reason.into()));
    }
}

fn claims(claims: Value) -> Plan {
    Plan {
        claims,
        ..Plan::default()
    }
}

fn now() -> i64 {
    std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() as i64
}

#[test]
fn a_person_signs_in_and_out() {
    let live = Live::new();
    let identity = Identity::google(&live);
    live.managed(required());
    let said = identity.mesa(&live, &["sign-in"]);
    let status = &said["data"];
    assert_eq!(status["locked"], Value::Null, "{said}");
    assert_eq!(status["person"]["email"], "ines@larkfield.example");
    assert_eq!(status["person"]["company"], "larkfield.example");
    assert_eq!(
        status["person"]["id"],
        "https://accounts.google.com#person-1"
    );
    assert_eq!(
        status["provider"],
        json!({"id": "google", "name": "Google", "tested": true})
    );

    let asked = identity.asked();
    let sent = |name: &str| field(&asked, name).unwrap_or_default();
    assert_eq!(sent("scope"), "openid email profile");
    assert_eq!(sent("code_challenge_method"), "S256");
    assert_eq!(sent("hd"), "larkfield.example");
    assert!(sent("redirect_uri").starts_with("http://127.0.0.1:"));
    let secrets = ["state", "nonce", "code_challenge"].map(sent);
    assert!(secrets.iter().all(|secret| secret.len() == 43));
    assert_ne!(secrets[0], secrets[1]);

    // The tokens and the client's secret are nowhere but in the Keychain.
    let kept = live.read(KEPT);
    assert!(kept.contains(REFRESH) && !kept.contains(SECRET) && !kept.contains("access"));
    let all = std::process::Command::new("grep")
        .args([
            "-rlE",
            &format!("{REFRESH}|{SECRET}|test-access-token|the-code"),
        ])
        .arg(&live.home)
        .output()
        .unwrap();
    let all = String::from_utf8(all.stdout).unwrap();
    assert_eq!(all.trim(), live.home.join(KEPT).display().to_string());
    assert!(!live.home.join(".mesa/sign-in.json").exists());
    let shown = identity.mesa(&live, &["config"]).to_string();
    assert!(!shown.contains(SECRET));

    let out = identity.mesa(&live, &["sign-out"]);
    assert_eq!(out["data"], json!({"signedOut": true}));
    assert!(!is_kept(&live));
    let status = identity.mesa(&live, &["sign-in", "status"]);
    assert_eq!(status["data"]["locked"]["reason"], "nobody");
    let again = identity.mesa(&live, &["sign-out"]);
    assert_eq!(again["data"], json!({"signedOut": false}));
}

#[test]
fn a_token_that_fails_one_check_signs_nobody_in() {
    let live = Live::new();
    let identity = Identity::google(&live);
    live.managed(required());
    let head = |head: Value| Plan {
        head,
        ..Plan::default()
    };
    let key = |key: Value| Plan {
        key,
        ..Plan::default()
    };
    let back = |back: Value| Plan {
        back,
        ..Plan::default()
    };
    let tokens = |tokens: Value| Plan {
        tokens,
        ..Plan::default()
    };
    let discovery = |discovery: Value| Plan {
        discovery,
        ..Plan::default()
    };
    let unsigned = Plan {
        unsigned: true,
        ..Plan::default()
    };
    let date = |date: &'static str| Plan {
        date: Some(date),
        ..Plan::default()
    };
    all_refused(
        &live,
        &identity,
        vec![
            // An account of no company, whatever its address ends in.
            ("no_company", claims(json!({"hd": null}))),
            ("company", claims(json!({"hd": "other.example"}))),
            (
                "iss",
                claims(json!({"iss": "https://accounts.google.example"})),
            ),
            ("signature", unsigned),
            ("alg", head(json!({"alg": "none"}))),
            ("alg", head(json!({"alg": "HS256"}))),
            ("crit", head(json!({"crit": ["b64"]}))),
            ("kid", head(json!({"kid": null}))),
            ("unknown_key", head(json!({"kid": "k2"}))),
            ("key", key(json!({"use": "enc"}))),
            ("key", key(json!({"kty": "EC"}))),
            ("aud", claims(json!({"aud": "another-client"}))),
            ("aud", claims(json!({"aud": [CLIENT, "another-client"]}))),
            ("azp", claims(json!({"azp": "another-client"}))),
            ("times", claims(json!({"exp": null}))),
            ("expired", claims(json!({"exp": now() - 600}))),
            (
                "not_yet",
                claims(json!({"iat": now() + 900, "exp": now() + 4000})),
            ),
            ("not_yet", claims(json!({"nbf": now() + 900}))),
            ("nonce", claims(json!({"nonce": "another"}))),
            ("nonce", claims(json!({"nonce": null}))),
            ("sub", claims(json!({"sub": null}))),
            ("no_id_token", tokens(json!({"id_token": null}))),
            ("token_shape", tokens(json!({"id_token": "a.b"}))),
            ("no_refresh_token", tokens(json!({"refresh_token": null}))),
            (
                "scope",
                tokens(json!({"scope": "openid https://www.googleapis.com/auth/drive"})),
            ),
            ("state", back(json!({"state": "another"}))),
            ("state", back(json!({"state": null}))),
            ("answer_iss", back(json!({"iss": "https://evil.example"}))),
            (
                "answer_iss",
                discovery(json!({"authorization_response_iss_parameter_supported": true})),
            ),
            (
                "access_denied",
                back(json!({"code": null, "error": "access_denied"})),
            ),
            (
                "admin_policy_enforced",
                back(json!({"code": null, "error": "admin_policy_enforced"})),
            ),
            // Words of a stranger are not repeated.
            (
                "unknown_error",
                back(json!({"code": null, "error": "Call-555-0100"})),
            ),
            ("no_code", back(json!({"code": null}))),
            (
                "discovery_issuer",
                discovery(json!({"issuer": "https://evil.example"})),
            ),
            (
                "endpoint_not_https",
                discovery(json!({"token_endpoint": "http://id.larkfield.example/token"})),
            ),
            (
                "endpoint_not_https",
                discovery(json!({"authorization_endpoint": "file:///etc/hosts"})),
            ),
            (
                "invalid_client",
                Plan {
                    fails: Some((401, "invalid_client")),
                    ..Plan::default()
                },
            ),
            ("mac_clock", date("Tue, 01 Jan 2019 10:00:00 GMT")),
            ("mac_clock", date("today")),
        ],
    );
    let busy = Plan {
        fails: Some((503, "unavailable")),
        ..Plan::default()
    };
    let said = refused(&live, &identity, busy);
    assert_eq!(said, ("sign_in_failed".into(), "status_503".into()));

    // What Google and others write differently and mean the same.
    for good in [
        claims(json!({"iss": "accounts.google.com"})),
        claims(json!({"aud": [CLIENT], "azp": CLIENT, "exp": now() - 60})),
        tokens(
            json!({"scope": "openid https://www.googleapis.com/auth/userinfo.email https://www.googleapis.com/auth/userinfo.profile"}),
        ),
        back(json!({"iss": "https://accounts.google.com"})),
    ] {
        identity.plan(good);
        let said = identity.mesa(&live, &["sign-in"]);
        let id = &said["data"]["person"]["id"];
        assert_eq!(id, "https://accounts.google.com#person-1", "{said}");
    }
}

#[test]
fn microsoft_is_asked_for_a_tenant_and_its_key() {
    let live = Live::new();
    let identity = Identity::new(&live, "https://login.microsoftonline.com/{tenantid}/v2.0");
    live.managed(
        json!({"signIn": {"provider": "microsoft", "clientId": CLIENT,
        "companies": [TENANT.to_uppercase()]}}),
    );
    let personal = "9188040d-6c67-4c5b-b112-36a304b66dad";
    let of = |tenant: &str| {
        let issuer = format!("https://login.microsoftonline.com/{tenant}/v2.0");
        claims(json!({"tid": tenant, "iss": issuer}))
    };
    let other_key = Plan {
        key: json!({"issuer": format!("https://login.microsoftonline.com/{personal}/v2.0")}),
        ..Plan::default()
    };
    all_refused(
        &live,
        &identity,
        vec![
            ("no_company", claims(json!({"tid": null}))),
            ("no_company", of("common")),
            ("no_company", of(personal)),
            ("company", of("00000000-3c5e-4f0a-9a51-0d2b7f6f8f10")),
            (
                "iss",
                claims(
                    json!({"iss": format!("https://login.microsoftonline.com/{personal}/v2.0")}),
                ),
            ),
            ("key_issuer", other_key),
            ("oid", claims(json!({"oid": null}))),
        ],
    );
    identity.plan(Plan::default());
    let said = identity.mesa(&live, &["sign-in"])["data"].clone();
    assert_eq!(said["person"]["company"], TENANT);
    let id = format!("https://login.microsoftonline.com/{TENANT}/v2.0#object-1");
    assert_eq!(said["person"]["id"], id.as_str());
    assert_eq!(
        (&said["required"], &said["provider"]["tested"]),
        (&json!(false), &json!(false))
    );
    let asked = identity.asked();
    let back = field(&asked, "redirect_uri").unwrap();
    assert!(back.starts_with("http://localhost:"), "{back}");
    let scope = field(&asked, "scope").unwrap();
    assert_eq!(scope, "openid email profile offline_access");
    assert!(
        !identity
            .bodies()
            .iter()
            .any(|body| body.contains("client_secret"))
    );
    let (_, text, _) = live.run(&["sign-in", "status"], "", &[]);
    assert!(
        text.contains("Microsoft (untested), not required"),
        "{text}"
    );
}

#[test]
fn another_provider_is_its_issuer_and_no_shared_one() {
    let live = Live::new();
    let identity = Identity::new(&live, "https://id.larkfield.example");
    let with = |issuer: &str| json!({"signIn": {"provider": "oidc", "clientId": CLIENT, "issuer": issuer}});
    live.managed(with(identity.issuer()));
    let wrong = claims(json!({"iss": "https://id.larkfield.example/"}));
    all_refused(&live, &identity, vec![("iss", wrong)]);
    identity.plan(Plan::default());
    let said = identity.mesa(&live, &["sign-in"])["data"].clone();
    assert_eq!(said["person"]["company"], identity.issuer(), "{said}");
    assert_eq!(said["provider"]["name"], "Other provider");
    for shared in [
        "https://accounts.google.com",
        "https://login.microsoftonline.com/x/v2.0",
    ] {
        live.managed(with(shared));
        let said = identity.mesa(&live, &["sign-in"]);
        let message = said["error"]["message"].as_str().unwrap();
        assert!(message.contains("names no company"), "{message}");
    }
}

#[test]
fn a_build_without_a_client_says_so() {
    let live = Live::new();
    let identity = Identity::google(&live);
    live.managed(json!({"signIn": {"provider": "google", "required": true,
        "companies": ["larkfield.example"]}}));
    let said = identity.mesa(&live, &["sign-in"]);
    let message = said["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("has no Google client of its own"),
        "{message}"
    );
    assert!(identity.asked().is_empty());
}

#[test]
fn a_sign_in_that_waits_shows_its_link_and_can_be_cancelled() {
    let live = Live::new();
    let identity = Identity::google(&live);
    live.managed(required());
    // A browser in which nothing happens.
    live.tool("open", "exit 0\n");
    let (waited, status) = std::thread::scope(|scope| {
        let waits = scope.spawn(|| identity.mesa(&live, &["sign-in"]));
        let status = loop {
            let status = identity.mesa(&live, &["sign-in", "status"])["data"].clone();
            if status["waiting"]["url"].is_string() {
                break status;
            }
            assert!(!waits.is_finished(), "{:?}", waits.join());
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        let cancelled = identity.mesa(&live, &["sign-in", "cancel"]);
        assert_eq!(cancelled["data"], json!({"cancelled": true}));
        (waits.join().unwrap(), status)
    });
    let url = status["waiting"]["url"].as_str().unwrap();
    assert!(
        url.starts_with("https://id.larkfield.example/authorize?"),
        "{url}"
    );
    assert_eq!(waited["error"]["code"], "cancelled");
    assert!(!is_kept(&live));
}
