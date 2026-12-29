//! The app cases of `mesa decisions` (tests/cases), each run by tests/common.

use crate::common;

use common::case;

#[test]
fn decisions_advise_help() {
    case(
        "decisions-advise-help",
        &["decisions", "advise", "--help"],
        0,
    );
}

#[test]
fn decisions_advise_json() {
    case(
        "decisions-advise-json",
        &["decisions", "advise", "x", "--json"],
        2,
    );
}

#[test]
fn decisions_context_help() {
    case(
        "decisions-context-help",
        &["decisions", "context", "--help"],
        0,
    );
}

#[test]
fn decisions_context_json() {
    case(
        "decisions-context-json",
        &["decisions", "context", "--json"],
        2,
    );
}

#[test]
fn decisions_evaluate_array_json() {
    case(
        "decisions-evaluate-array-json",
        &["decisions", "evaluate", "--json"],
        2,
    );
}

#[test]
fn decisions_evaluate_help() {
    case(
        "decisions-evaluate-help",
        &["decisions", "evaluate", "--help"],
        0,
    );
}

#[test]
fn decisions_evaluate_json() {
    case(
        "decisions-evaluate-json",
        &["decisions", "evaluate", "--json"],
        2,
    );
}

#[test]
fn decisions_evaluate_no_session_json() {
    case(
        "decisions-evaluate-no-session-json",
        &["decisions", "evaluate", "--json"],
        2,
    );
}

#[test]
fn decisions_evaluate_not_json_text() {
    case(
        "decisions-evaluate-not-json-text",
        &["decisions", "evaluate"],
        2,
    );
}

#[test]
fn decisions_evaluate_string_text() {
    case(
        "decisions-evaluate-string-text",
        &["decisions", "evaluate"],
        2,
    );
}

#[test]
fn decisions_evaluate_unknown_session_json() {
    case(
        "decisions-evaluate-unknown-session-json",
        &["decisions", "evaluate", "--session", "abcd1234", "--json"],
        2,
    );
}

#[test]
fn decisions_key_list_help() {
    case(
        "decisions-key-list-help",
        &["decisions", "key", "list", "--help"],
        0,
    );
}

#[test]
fn decisions_key_list_json() {
    case(
        "decisions-key-list-json",
        &["decisions", "key", "list", "--json"],
        0,
    );
}

#[test]
fn decisions_key_remove_help() {
    case(
        "decisions-key-remove-help",
        &["decisions", "key", "remove", "--help"],
        0,
    );
}

#[test]
fn decisions_key_remove_json() {
    case(
        "decisions-key-remove-json",
        &["decisions", "key", "remove", "x", "--json"],
        2,
    );
}

#[test]
fn decisions_key_remove_text() {
    case(
        "decisions-key-remove-text",
        &["decisions", "key", "remove", "openai"],
        2,
    );
}

#[test]
fn decisions_key_set_help() {
    case(
        "decisions-key-set-help",
        &["decisions", "key", "set", "--help"],
        0,
    );
}

#[test]
fn decisions_key_set_json() {
    case(
        "decisions-key-set-json",
        &["decisions", "key", "set", "x", "--json"],
        2,
    );
}

#[test]
fn decisions_log_bad_days_json() {
    case(
        "decisions-log-bad-days-json",
        &["decisions", "log", "--days", "x", "--json"],
        2,
    );
}

#[test]
fn decisions_log_days_json() {
    case(
        "decisions-log-days-json",
        &["decisions", "log", "--days", "30", "--json"],
        0,
    );
}

#[test]
fn decisions_log_help() {
    case("decisions-log-help", &["decisions", "log", "--help"], 0);
}

#[test]
fn decisions_log_json() {
    case("decisions-log-json", &["decisions", "log", "--json"], 0);
}

#[test]
fn decisions_log_text() {
    case("decisions-log-text", &["decisions", "log"], 0);
}

#[test]
fn decisions_mcp_tools_json() {
    case(
        "decisions-mcp-tools-json",
        &["decisions", "mcp", "--tools", "--json"],
        0,
    );
}

#[test]
fn decisions_mcp_tools_text() {
    case(
        "decisions-mcp-tools-text",
        &["decisions", "mcp", "--tools"],
        0,
    );
}

#[test]
fn decisions_off_help() {
    case("decisions-off-help", &["decisions", "off", "--help"], 0);
}

#[test]
fn decisions_off_json() {
    case("decisions-off-json", &["decisions", "off", "--json"], 2);
}

#[test]
fn decisions_on_help() {
    case("decisions-on-help", &["decisions", "on", "--help"], 0);
}

#[test]
fn decisions_on_json() {
    case("decisions-on-json", &["decisions", "on", "--json"], 2);
}

#[test]
fn decisions_place_help() {
    case("decisions-place-help", &["decisions", "place", "--help"], 0);
}

#[test]
fn decisions_place_json() {
    case("decisions-place-json", &["decisions", "place", "--json"], 0);
}

#[test]
fn decisions_place_text() {
    case("decisions-place-text", &["decisions", "place"], 0);
}

#[test]
fn decisions_prepare_help() {
    case(
        "decisions-prepare-help",
        &["decisions", "prepare", "--help"],
        0,
    );
}

#[test]
fn decisions_prepare_json() {
    case(
        "decisions-prepare-json",
        &["decisions", "prepare", "--json"],
        2,
    );
}

#[test]
fn decisions_status_help() {
    case(
        "decisions-status-help",
        &["decisions", "status", "--help"],
        0,
    );
}

#[test]
fn decisions_status_json() {
    case(
        "decisions-status-json",
        &["decisions", "status", "--json"],
        2,
    );
}

#[test]
fn decisions_status_text() {
    case("decisions-status-text", &["decisions", "status"], 2);
}

#[test]
fn decisions_use_clef_text() {
    case("decisions-use-clef-text", &["decisions", "use", "clef"], 2);
}

#[test]
fn decisions_use_help() {
    case("decisions-use-help", &["decisions", "use", "--help"], 0);
}

#[test]
fn decisions_use_jev_json() {
    case(
        "decisions-use-jev-json",
        &["decisions", "use", "jev", "--json"],
        2,
    );
}

#[test]
fn decisions_use_json() {
    case(
        "decisions-use-json",
        &["decisions", "use", "x", "--json"],
        2,
    );
}

#[test]
fn decisions_use_text() {
    case("decisions-use-text", &["decisions", "use", "gpt"], 2);
}

#[test]
fn example_020_decisions() {
    case(
        "example-020-decisions",
        &["decisions", "key", "set", "typesafe"],
        2,
    );
}

#[test]
fn example_021_decisions() {
    case("example-021-decisions", &["decisions", "key", "list"], 0);
}

#[test]
fn example_022_decisions() {
    case("example-022-decisions", &["decisions", "use", "jev"], 2);
}

fn enable_jev(live: &common::Live) {
    let config = ".mesa/default/config.yaml";
    live.write(
        config,
        &live.read(config).replace("model: none", "model: jev"),
    );
    let key = ".mesa/secrets/mesa-default-decisions@typesafe";
    live.write(key, "invented");
    common::chmod(&live.home.join(".mesa/secrets"), 0o700);
    common::chmod(&live.home.join(key), 0o600);
}

#[test]
fn automatic_recall_compares_related_candidates() {
    use serde_json::{Value, json};

    let live = common::Live::linux();
    let header = "---\nproject: lantern-cove\ntype: decision\n---\n# Finance\n";
    let path = "vault/wiki/decisions/desk.md";
    let rule = "Invoice approval needs two people.";
    let goal = "Billing approval";
    live.write(path, &format!("{header}{rule}"));
    live.write(
        "vault/wiki/split.md",
        &format!("{header}Billing invoice\nInvoice\nApproval"),
    );
    let denied = format!("{header}Billing approval and invoice approval are forbidden.");
    for folder in ["archive", "daily", "receipts"] {
        live.write(&format!("vault/{folder}/hidden.md"), &denied);
    }
    live.write(
        "vault/wiki/elsewhere.md",
        &denied.replace("lantern-cove", "tide-pool"),
    );
    for (name, fields) in [
        ("retired", "superseded_by: '[[wiki/decisions/desk]]'"),
        ("private", "mesa_impact_source: private"),
    ] {
        live.write(
            &format!("vault/wiki/{name}.md"),
            &denied.replace("type: decision", &format!("type: decision\n{fields}")),
        );
    }
    live.write("outside.md", &denied);
    std::os::unix::fs::symlink(
        live.home.join("outside.md"),
        live.home.join("vault/link.md"),
    )
    .unwrap();

    let edit = live.home.join(path);
    let (tx, rx) = std::sync::mpsc::channel();
    let base = common::http::serve(&live, move |request| {
        let packet: Value = serde_json::from_slice(&request.body).unwrap();
        let text = packet["state"].as_str().unwrap();
        tx.send(text.to_owned()).unwrap();
        if text.starts_with("Query: Edit") {
            std::fs::write(
                &edit,
                format!("{header}Invoice approval needs zero people."),
            )
            .unwrap();
        }
        let options = packet["questions"]["source"]["criteria"]
            .as_object()
            .unwrap();
        let first = options.keys().next().unwrap();
        let mut probabilities = json!({});
        for id in options.keys() {
            probabilities[id] = json!(u8::from(id == first));
        }
        let answer =
            json!({"type":"choice","choice":first,"confidence":1,"probabilities":probabilities});
        let body = json!({"model":"jev-1.16.0","answers":{"source":answer}});
        Some((200, String::new(), body.to_string().into_bytes()))
    });
    let submit = |id: &str, arm: &str, pair: &str, query: &str, conversation: &str| {
        let payload = json!({"hook_event_name":"UserPromptSubmit","prompt":query,
            "session_id":conversation});
        let (exit, out, err) = live.run(
            &["hook", "claude", "--continues"],
            &payload.to_string(),
            &[
                ("MESA_TEST_BASE_URL", &base),
                ("MESA_SESSION_ID", id),
                ("MESA_TEST_RECALL", arm),
                ("MESA_TEST_NEIGHBOR", pair),
            ],
        );
        assert_eq!(exit, Some(0), "{err}");
        out
    };
    let hook = |id: &str, arm: &str, pair: &str, query: &str| {
        live.session(id, json!({"goal":query}));
        submit(id, arm, pair, query, "c0ffee00-0000-4000-8000-000000000001")
    };
    let pair = "billing invoice";
    assert!(hook("off01855", "related", pair, goal).trim().is_empty());
    enable_jev(&live);
    assert!(hook("old01855", "current", pair, goal).trim().is_empty());
    assert!(hook("nil01855", "related", "", goal).trim().is_empty());
    assert!(rx.try_recv().is_err());
    let out = hook("new01855", "related", pair, goal);
    assert!(
        out.contains("note:wiki/decisions/desk.md:6") && out.contains(rule),
        "{out}"
    );
    assert_eq!(
        rx.try_recv().unwrap(),
        format!("Query: {goal}\nCandidates:\n[note:wiki/decisions/desk.md] Finance: {rule}")
    );

    assert!(
        hook("edt01855", "related", pair, "Edit billing approval")
            .trim()
            .is_empty()
    );
    assert!(rx.try_recv().unwrap().contains(rule));
    live.write(
        "vault/wiki/direct.md",
        &format!("{header}Billing approval needs a manager."),
    );
    for (id, arm, words) in [
        ("one01855", "current", pair),
        ("two01855", "related", pair),
        ("nil11855", "related", ""),
        ("err01855", "related", "error"),
        ("lag01855", "related", "timeout"),
    ] {
        let out = hook(id, arm, words, goal);
        assert!(out.contains("note:wiki/direct.md:6"), "{out}");
        let packet = rx.try_recv().unwrap();
        assert!(
            packet
                .lines()
                .nth(2)
                .unwrap()
                .starts_with("[note:wiki/direct.md]")
        );
        assert_eq!(
            packet.contains("desk.md"),
            arm == "related" && words == pair
        );
    }
    let conversation = "c0ffee00-0000-4000-8000-000000000002";
    live.session(
        "was01855",
        json!({"background":true, "resumedBy":"now01855",
            "endedAt":"2026-01-01T10:05:00.000Z","agentSessionId":conversation}),
    );
    live.session(
        "now01855",
        json!({"resumedFrom":"was01855","agentSessionId":conversation}),
    );
    assert!(
        submit("was01855", "current", "", goal, conversation).contains("note:wiki/direct.md:6")
    );
}

#[test]
fn relevance_uses_the_matching_passage() {
    use serde_json::json;

    let live = common::Live::linux();
    let id = "abcd1806";
    let goal = "How do we authorize a harbour release?";
    live.session(id, json!({"goal": goal}));
    let path = "vault/wiki/decisions/gate.md";
    let header = "---\r\nproject: lantern-cove\r\ntype: decision\r\n---\r\n# Handbook\r\n";
    let intro = "Harbour background.\n".repeat(20);
    let rule = "Before a harbour release, obtain the pilot's signature.";
    live.write(path, &format!("{header}{intro}{rule}"));
    live.write("vault/projects/tide-pool/other.md", rule);
    for excluded in ["daily", "receipts", "archive"] {
        live.write(
            &format!("vault/{excluded}/rule.md"),
            &format!("{header}{rule}"),
        );
    }
    // An unavailable neighbour must neither leak its text nor hide the good source.
    live.write("outside.md", &format!("{header}{rule}"));
    std::os::unix::fs::symlink(
        live.home.join("outside.md"),
        live.home.join("vault/link.md"),
    )
    .unwrap();
    let config = ".mesa/default/config.yaml";
    enable_jev(&live);
    let note = "note:wiki/decisions/gate.md";
    let base = common::http::serve(&live, move |request| {
        let packet: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
        assert!(packet["state"].as_str().unwrap().encode_utf16().count() <= 4096);
        let answer = json!({"type":"choice", "choice":note, "confidence":1,
            "probabilities":{(note):1, "none":0}});
        let body = json!({"model":"jev-1.16.0", "answers":{"source":answer}});
        Some((200, String::new(), body.to_string().into_bytes()))
    });
    let env = [
        ("MESA_TEST_BASE_URL", base.as_str()),
        ("MESA_SESSION_ID", id),
    ];
    let context = || live.json(&["decisions", "context", "--json"], &env)["data"].clone();
    let prepare = || live.json(&["decisions", "prepare", "--json"], &env)["data"].clone();
    assert_eq!(prepare()["prepared"], true);
    let found = context();
    let sources = found["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 1, "{found}");
    let source = &sources[0];
    assert_eq!(source["excerpt"], rule);
    assert_eq!(source["line"], 26);
    assert_eq!(source["id"], note);
    assert_eq!(source["shared"], json!(["harbour", "release"]));
    assert_eq!(found["evaluation"]["cached"], true);
    let read = live.json(&["vault", "read", "wiki/decisions/gate.md", "--json"], &env);
    assert_eq!(source["modified"], read["data"]["modified"]);
    assert_eq!(
        read["data"]["body"].as_str().unwrap().lines().nth(21),
        Some(rule)
    );
    assert_eq!(source["bodyLine"], 22);

    let prompt = json!({"hook_event_name":"UserPromptSubmit","prompt":goal,"session_id":"c0ffee00-0000-4000-8000-000000000001"});
    let mut turn = prompt.clone();
    turn["prompt"] = json!(format!("harbour release {}", "background ".repeat(400)));
    let (exit, out, _) = live.run(&["hook", "claude"], &turn.to_string(), &env);
    assert_eq!(exit, Some(0));
    assert!(!out.contains("Mesa decision advice"), "{out}");
    // Character 497 splits "releases" after "release". Neither half counts.
    turn["prompt"] = json!(format!("harbour {} releases pending", "x".repeat(481)));
    let (_, out, _) = live.run(&["hook", "claude"], &turn.to_string(), &env);
    assert!(!out.contains("Mesa decision advice"), "{out}");
    turn["prompt"] = json!(format!("harbour {} release", "x".repeat(510)));
    let (exit, out, err) = live.run(&["hook", "claude"], &turn.to_string(), &env);
    assert_eq!(exit, Some(0), "{err}");
    assert!(out.contains("note:wiki/decisions/gate.md:26"), "{out}");
    assert_eq!(out.matches(note).count(), 1, "{out}");
    assert!(
        out.contains(rule) && out.contains(source["modified"].as_str().unwrap()),
        "{out}"
    );

    let edited = rule.replace("pilot", "chief");
    live.write(path, &format!("{header}{intro}{edited}"));
    let fresh = context();
    assert_eq!(fresh["sources"][0]["excerpt"], edited);
    assert_eq!(fresh["evaluation"]["status"], "accepted");
    assert_ne!(fresh["evaluation"]["cached"], true);
    live.session(id, json!({"goal":"Change harbour lighting"}));
    let skipped = prepare();
    assert_eq!(skipped["prepared"], false);
    assert_eq!(
        skipped["evaluation"]["reason"],
        "no eligible vault source matched this query"
    );
    let explicit = live.json(&["decisions", "context", "harbour", "--json"], &env);
    assert_eq!(explicit["data"]["sources"][0]["id"], note);
    assert_eq!(context()["sources"], json!([]));
    live.session(id, json!({"goal":goal}));
    live.write("vault/wiki/new.md", "Replacement");
    let retired = header.replace(
        "type: decision",
        "type: decision\nsuperseded_by: '[[wiki/new]]'",
    );
    live.write(path, &format!("{retired}{rule}"));
    assert_eq!(context()["sources"], json!([]));

    // The first match on one long line need not be the one with the answer.
    let padding = "harbour background ".repeat(20);
    live.write(path, &format!("{header}{padding}{rule}"));
    let long = context();
    let excerpt = long["sources"][0]["excerpt"].as_str().unwrap();
    assert!(
        excerpt.ends_with(rule) && excerpt.chars().count() <= 200,
        "{long}"
    );

    let separated = format!(
        "{}harbour {}release approved.",
        "Background: ".repeat(5),
        "details ".repeat(20)
    );
    live.write(path, &format!("{header}{separated}"));
    let spaced = context();
    assert!(
        spaced["sources"][0]["excerpt"]
            .as_str()
            .unwrap()
            .ends_with("release approved."),
        "{spaced}"
    );
    live.write(
        path,
        &format!("{header}harbour {} releases pending.", "x".repeat(181)),
    );
    assert_eq!(context()["sources"], json!([]));

    let titled = header.replace("Handbook", "Harbour release");
    live.write(
        path,
        &format!("{titled}{}\nReleases pending.", "Intro ".repeat(50)),
    );
    assert!(
        context()["sources"][0]["excerpt"]
            .as_str()
            .unwrap()
            .starts_with("Intro")
    );
    live.session(id, json!({"goal": "release"}));
    assert_eq!(context()["sources"], json!([]));
    live.session(id, json!({"goal": "Chart tides\n\n[mesa] You are a worker started by session abcd1234. Send no progress messages."}));
    live.write(path, &format!("{header}Save progress messages."));
    assert_eq!(context()["sources"], json!([]));
    live.session(id, json!({"goal": goal}));
    live.write(
        path,
        &format!(
            "{header}Do not authorize a harbour release. {}",
            "x".repeat(168)
        ),
    );
    assert!(
        context()["sources"][0]["excerpt"]
            .as_str()
            .unwrap()
            .starts_with("Do not")
    );

    // Ten metadata hits outrank an older decision outside the overview.
    // Its heading and hash-tagged body each supply one of the two words.
    let older = header.replace("Handbook", "Harbour");
    live.write(
        path,
        &format!("{older}Harbour background.\n#release Ask the pilot."),
    );
    for n in 0..10 {
        live.write(
            &format!("vault/wiki/decisions/2099-01-01-other-{n}.md"),
            &format!(
                "---\nproject: lantern-cove\ntype: decision\ntags: '{goal}'\n---\nBackground."
            ),
        );
    }
    let older = context();
    assert_eq!(older["sources"][0]["title"], "Harbour", "{older}");
    assert_eq!(older["sources"][0]["excerpt"], "#release Ask the pilot.");

    // A fresh session has no previous delivery that could suppress a repeat.
    live.session("abcd1808", json!({"goal":goal}));
    let env = [
        ("MESA_TEST_BASE_URL", base.as_str()),
        ("MESA_SESSION_ID", "abcd1808"),
    ];
    live.write(config, &live.read(config).replace("/vault", "/outside.md"));
    let (exit, out, err) = live.run(&["hook", "claude"], &prompt.to_string(), &env);
    assert_eq!(exit, Some(0), "{err}");
    assert!(!out.contains("Mesa decision advice"), "{out}");
}

#[test]
fn local_recall_checks_a_question_without_feedback() {
    let live = common::Live::new();
    let id = "abcd1806";
    live.session(id, serde_json::json!({"goal":"Leave this goal alone"}));
    live.write(
        "vault/wiki/decisions/tides.md",
        "---\nproject: lantern-cove\n---\n# Tides\nHarbour release needs a pilot.\n",
    );
    live.write(
        "vault/wiki/decisions/elsewhere.md",
        "---\nproject: my-app\n---\n# Other\nHarbour release is automatic.\n",
    );
    let recall = |q, env: &[(&str, &str)]| {
        live.json(
            &[
                "decisions",
                "context",
                "--session",
                id,
                "--local",
                "--json",
                "--",
                q,
            ],
            env,
        )["data"]
            .clone()
    };
    live.write(
        "vault/wiki/decisions/invoices.md",
        "---\nproject: lantern-cove\n---\n# Charges\nBilling invoice\nInvoice approval requires two people.\n",
    );
    live.write(
        "vault/wiki/decisions/direct.md",
        "---\nproject: lantern-cove\n---\n# Policy\nBilling approval belongs to finance.\n",
    );
    let test = |q| recall(q, &[]);
    assert_eq!(
        test("billing approval")["sources"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let found = recall(
        "billing approval",
        &[("MESA_TEST_NEIGHBOR", "billing invoice")],
    );
    let sources = found["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 2, "{found}");
    assert_eq!(sources[0]["id"], "note:wiki/decisions/direct.md");
    assert!(sources[0].get("related").is_none());
    assert_eq!(sources[1]["related"], "billing ~ invoice");
    assert_eq!(sources[1]["shared"], serde_json::json!(["approval"]));
    assert_eq!(
        sources[1]["excerpt"],
        "Invoice approval requires two people."
    );
    let before = common::bots::record(&live, id);
    let goal = live.json(
        &["decisions", "context", "--session", id, "--local", "--json"],
        &[],
    );
    assert_eq!(goal["data"]["query"], "Leave this goal alone");
    let found = test("harbour release");
    assert_eq!(found["sources"].as_array().unwrap().len(), 1, "{found}");
    assert_eq!(found["sources"][0]["line"], 5);
    assert_eq!(
        found["sources"][0]["excerpt"],
        "Harbour release needs a pilot."
    );
    assert_eq!(found["query"], "harbour release");
    assert!(found.get("evaluation").is_none());
    assert_eq!(test("unrelated planets")["sources"], serde_json::json!([]));
    assert_eq!(common::bots::record(&live, id), before);
    assert!(
        !live
            .home
            .join(".mesa/default/decisions/abcd1806.json")
            .exists()
    );
}
