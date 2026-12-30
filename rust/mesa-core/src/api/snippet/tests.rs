use super::*;

#[test]
fn keeps_templates_quotes_apostrophes_and_omits_private_values() {
    let pair = |key: &str| Pair {
        key: key.into(),
        value: "private".into(),
        description: String::new(),
        enabled: true,
    };
    let request: Request = serde_json::from_value(serde_json::json!({
        "id":"r","name":"Add","method":"POST","description":"","folder":"",
        "url":"{{base}}/O'Brien?api%5Fkey=private&limit=10#private",
        "headers":[pair("Authorization"),pair("Cookie"),pair("X-Custom")],
        "body":"private","settings":crate::api::Settings::default()
    }))
    .unwrap();
    let text = render(Input {
        request,
        authorization: Default::default(),
        _variables: vec![pair("base")],
        language: Language::Curl,
    })
    .unwrap()
    .snippet;
    assert!(text.contains(r"O'\''Brien?api%5Fkey={{secret}}&limit=10"));
    assert!(text.contains("--data-raw '{{body}}'"));
    assert!(!text.contains("private"));
}
