use super::*;
use crate::api::transport;
use serde_json::json;

fn capture(body: &str) -> Response {
    serde_json::from_value(json!({
        "status": 422, "elapsedMs": 10, "bytes": body.len(), "headers": [], "body": body
    }))
    .unwrap()
}

#[test]
fn offline_suggestions_exclude_credentials_masks_and_conflicting_types() {
    let mut response = capture(
        r#"{"result":"Bearer invented-secret","masked":"[redacted]","id":"7","count":7,"ok":true}"#,
    );
    let checks: Vec<Check> = serde_json::from_value(json!([
        {"kind":"jsonEquals","value":{"pointer":"/id","equals":"7"}},
        {"kind":"jsonType","value":{"pointer":"/count","type":"string"}},
        {"kind":"jsonPointer","value":"/result"},
        {"kind":"jsonType","value":{"pointer":"/masked","type":"string"}}
    ]))
    .unwrap();
    let suggestions = transport::recheck(&mut response, &checks, vec![]);
    assert_eq!(
        response
            .outcomes
            .iter()
            .map(|r| r.passed)
            .collect::<Vec<_>>(),
        [false, false, true, false]
    );
    assert!(response.outcomes[3].actual.contains("Unavailable"));
    assert!(
        !serde_json::to_string(&response.outcomes)
            .unwrap()
            .contains("invented-secret")
    );
    let text = serde_json::to_string(&suggestions).unwrap();
    for excluded in [
        "invented-secret",
        MASK,
        "/masked",
        "/result",
        "/id",
        "/count",
    ] {
        assert!(!text.contains(excluded), "{text}");
    }
    assert!(text.contains("/ok"));
}

#[test]
fn exact_checks_keep_u64_but_refuse_rounded_integers_even_in_arrays() {
    let check = |equals: &str| Check::JsonEquals {
        pointer: "/id".into(),
        equals: equals.into(),
    };
    let max = check("18446744073709551615");
    let rounded = check("18446744073709551616");
    assert!(max.validate().is_ok());
    assert!(rounded.validate().is_err());
    assert!(check("[18446744073709551617]").validate().is_err());
    let mut response = capture(r#"{"id":18446744073709551615}"#);
    transport::recheck(&mut response, &[max], vec![]);
    assert!(response.outcomes[0].passed);
    let response = capture(r#"{"id":18446744073709551617}"#);
    let outcome = evaluate(&[rounded], &response, Source::Live).remove(0);
    assert!(!outcome.passed);
    assert!(outcome.actual.contains("precision"));
}
