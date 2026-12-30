//! The app cases of `mesa logs` (tests/cases), each run by tests/common.

use crate::common;

use common::case;
use serde_json::json;

#[test]
fn example_031_logs() {
    case("example-031-logs", &["logs", "b2c3d4e5", "--tail", "50"], 3);
}

#[test]
fn logs_add_help() {
    case("logs-add-help", &["logs", "add", "--help"], 0);
}

#[test]
fn logs_add_json() {
    case("logs-add-json", &["logs", "add", "README.md", "--json"], 2);
}

#[test]
fn logs_add_text() {
    case("logs-add-text", &["logs", "add", "x.log"], 2);
}

#[test]
fn logs_rejects_unknown_agents_before_a_read() {
    let live = common::Live::new();
    for action in ["ask", "query", "session"] {
        let (code, out, _) = live.run(
            &["logs", action, "sample", "--agent=missing", "--json"],
            "",
            &[],
        );
        assert_eq!(code, Some(2));
        assert!(out.contains("--agent must be"), "{out}");
    }
}

/// `logs ask --entry`: the entry is read by its id however old it is, and what the agent is given is
/// that entry whole and masked, with its trace, instead of the newest entries.
#[test]
fn logs_ask_about_an_entry() {
    let live = common::Live::new();
    let entry = |id: &str, time: &str, message: &str| {
        json!({"insertId": id, "timestamp": time, "severity": "ERROR", "trace": "projects/x/traces/t1",
            "resource": {"labels": {"container_name": "harbor"}},
            "httpRequest": {"status": 503, "remoteIp": "10.0.0.12"},
            "jsonPayload": {"message": message, "company": "Lantern Cove"}})
    };
    let asked = entry(
        "asked1",
        "2026-01-02T09:00:00Z",
        "The bell failed for kim@example.com",
    );
    let traced = entry("trace1", "2026-01-02T08:59:59Z", "Rang twice");
    let newest = entry("newest1", "2026-01-05T09:00:00Z", "Unrelated");
    live.write("asked.json", &json!([asked]).to_string());
    live.write("traced.json", &json!([asked, traced]).to_string());
    live.write("newest.json", &json!([newest]).to_string());
    live.tool(
        "gcloud",
        r#"echo "$*" >> "$HOME/gcloud-asked"
case "$*" in
  *'--project lantern-cove-9 '*) echo 'not here' >&2; exit 1 ;;
  *insertId=*) cat "$HOME/asked.json" ;;
  *trace:*) cat "$HOME/traced.json" ;;
  *'container_name="harbor"'* | *'severity>=ERROR'*) echo '[]' ;;
  'logging read '*) cat "$HOME/newest.json" ;;
  *) echo 'not here' >&2; exit 1 ;;
esac"#,
    );
    live.tool(
        "claude",
        r#"case "$1" in agents) echo '[]'; exit 0 ;; --version) echo '2.1.358'; exit 0 ;; esac
cat > "$HOME/ask"
echo '{"type":"result","subtype":"success","is_error":false,"result":"It failed [asked1].","session_id":"36c173f2-803e-4845-bd97-a032b37c6d6d","duration_ms":5}'"#,
    );
    let config = live.read(".mesa/default/config.yaml").replace(
        "logs:\n",
        "logs:\n  gcp: { projects: [tide-tables-123, lantern-cove-9], envs: { beta: 'resource.labels.cluster_name=\"beta\"' } }\n",
    );
    live.write(".mesa/default/config.yaml", &config);
    let ask = |more: &[&str]| {
        let args = [&["logs", "ask", "Why?", "--json"], more].concat();
        live.said(&args, "", &[])
    };
    let said = ask(&["--entry=tide-tables-123/asked1@2026-01-02T09:00:00Z"]);
    assert_eq!(said["data"]["cited"], json!(["asked1"]), "{said}");
    let given = live.read("ask");
    let whole = r#""detail":{"httpRequest":{"status":503,"remoteIp":"<ip>"}}"#;
    for part in ["The bell failed for <email>", whole, "Rang twice"] {
        assert!(given.contains(part), "{part}\n{given}");
    }
    assert!(
        !given.contains("newest1") && !given.contains("kim@"),
        "{given}"
    );
    let reads = live.read("gcloud-asked");
    let by_id = reads.lines().find(|l| l.contains("insertId=")).unwrap();
    assert!(
        by_id.contains(r#"cluster_name="beta""#) && by_id.contains("2026-01-02T09:00:00"),
        "{by_id}"
    );

    // A follow-up of the whole range still has what the answer cited.
    let id = said["data"]["conversation"].as_str().unwrap();
    ask(&[&format!("--conversation={id}")]);
    let given = live.read("ask");
    assert!(
        given.contains("newest1") && given.contains("The entries those answers cited"),
        "{given}"
    );
    assert!(given.contains("The bell failed for <email>"), "{given}");

    // A project that cannot be read is a warning beside what the others gave.
    let gone = "--entry=lantern-cove-9/gone1";
    let said = ask(&["--entry=tide-tables-123/asked1", gone]);
    assert_eq!(said["data"]["entries"][0]["id"], "asked1", "{said}");
    let warnings = said["data"]["warnings"].to_string();
    assert!(warnings.contains("lantern-cove-9"), "{said}");
    assert_eq!(ask(&[gone])["ok"], false);
    let both = ask(&[gone, "--group=tide-tables-123/g1"]);
    assert_eq!(both["error"]["code"], "usage", "{both}");

    let wrong = ask(&["--entry=asked1"]);
    assert_eq!(wrong["error"]["code"], "usage", "{wrong}");

    // The services picked still say it reads prod.
    let prod = ask(&[
        "--entry=tide-tables-123/asked1",
        "--service=tide-tables-123/harbor-prod",
    ]);
    assert_eq!(prod["error"]["code"], "needs_approval", "{prod}");
}

/// A question about an error group tells how it varies, and says when the group is not there.
#[test]
fn logs_ask_about_a_group() {
    let live = common::Live::new();
    let entry = |id: &str, time: &str, company: &str| {
        json!({"insertId": id, "timestamp": time, "severity": "ERROR",
            "resource": {"labels": {"container_name": "harbor"}},
            "jsonPayload": {"message": "TideError: the bell failed", "company": company}})
    };
    let entries = [
        entry("bell2", "2026-01-05T09:00:01Z", "Lantern Cove"),
        entry("bell1", "2026-01-05T09:00:00Z", "Harbor Inn"),
    ];
    live.write("errors.json", &json!(entries).to_string());
    live.tool(
        "gcloud",
        r#"case "$*" in 'logging read '*) cat "$HOME/errors.json" ;; *) echo 'not here' >&2; exit 1 ;; esac"#,
    );
    live.tool(
        "claude",
        r#"case "$1" in agents) echo '[]'; exit 0 ;; --version) echo '2.1.358'; exit 0 ;; esac
cat > "$HOME/ask"
echo '{"type":"result","subtype":"success","is_error":false,"result":"It failed.","session_id":"36c173f2-803e-4845-bd97-a032b37c6d6d","duration_ms":5}'"#,
    );
    let config = live.read(".mesa/default/config.yaml").replace(
        "logs:\n",
        "logs:\n  gcp: { projects: [tide-tables-123], envs: { beta: 'resource.labels.cluster_name=\"beta\"' } }\n",
    );
    live.write(".mesa/default/config.yaml", &config);
    let read = live.said(
        &["logs", "errors", "--env=beta", "--since=30d", "--json"],
        "",
        &[],
    );
    let id = read["data"]["groups"][0]["id"]
        .as_str()
        .unwrap_or_else(|| panic!("{read}"));
    let given = |group: &str| {
        let group = format!("--group=tide-tables-123/{group}");
        let args = [
            "logs",
            "ask",
            "Why?",
            "--env=beta",
            "--since=30d",
            "--json",
            &group,
        ];
        let said = live.said(&args, "", &[]);
        assert_eq!(said["ok"], true, "{said}");
        live.read("ask")
    };
    let known = given(id);
    for part in [
        "those asked about, then the",
        "Lantern Cove",
        "Harbor Inn",
        "bell2",
    ] {
        assert!(known.contains(part), "{part}\n{known}");
    }
    assert!(given("gone").contains("not among these in this range"));
}

#[test]
fn logs_ask_json() {
    case(
        "logs-ask-json",
        &["logs", "ask", "what fails?", "--json"],
        3,
    );
}

#[test]
fn logs_ask_text() {
    case("logs-ask-text", &["logs", "ask", "what fails?"], 3);
}

#[test]
fn logs_asking_json() {
    case(
        "logs-asking-json",
        &["logs", "asking", "tok-12345", "--json"],
        0,
    );
}

#[test]
fn logs_queries_json() {
    case("logs-queries-json", &["logs", "queries", "--json"], 0);
}

#[test]
fn logs_asks_help() {
    case("logs-asks-help", &["logs", "asks", "--help"], 0);
}

#[test]
fn logs_asks_json() {
    case("logs-asks-json", &["logs", "asks", "--json"], 0);
}

#[test]
fn logs_asks_text() {
    case("logs-asks-text", &["logs", "asks"], 0);
}

#[test]
fn logs_counts_help() {
    case("logs-counts-help", &["logs", "counts", "--help"], 0);
}

#[test]
fn logs_counts_json() {
    case(
        "logs-counts-json",
        &["logs", "counts", "--metric", "x", "--json"],
        2,
    );
}

#[test]
fn logs_counts_project_json() {
    case(
        "logs-counts-project-json",
        &[
            "logs",
            "counts",
            "--metric",
            "x",
            "--project",
            "p",
            "--json",
        ],
        3,
    );
}

#[test]
fn logs_counts_text() {
    case("logs-counts-text", &["logs", "counts", "--metric", "x"], 2);
}

#[test]
fn logs_deploys_help() {
    case("logs-deploys-help", &["logs", "deploys", "--help"], 0);
}

#[test]
fn logs_deploys_json() {
    case("logs-deploys-json", &["logs", "deploys", "--json"], 3);
}

#[test]
fn logs_deploys_service_json() {
    case(
        "logs-deploys-service-json",
        &["logs", "deploys", "--service", "p/s", "--json"],
        3,
    );
}

#[test]
fn logs_deploys_text() {
    case(
        "logs-deploys-text",
        &["logs", "deploys", "--since", "1d"],
        3,
    );
}

#[test]
fn logs_enable_json() {
    case(
        "logs-enable-json",
        &["logs", "enable", "tide-tables-123", "--json"],
        3,
    );
}

#[test]
fn logs_envs_help() {
    case("logs-envs-help", &["logs", "envs", "--help"], 0);
}

#[test]
fn logs_envs_json() {
    case("logs-envs-json", &["logs", "envs", "--json"], 0);
}

#[test]
fn logs_envs_project_json() {
    case(
        "logs-envs-project-json",
        &["logs", "envs", "--project", "tide-tables-123", "--json"],
        0,
    );
}

#[test]
fn logs_errors_env_json() {
    case(
        "logs-errors-env-json",
        &["logs", "errors", "--env", "prod", "--since", "6h", "--json"],
        3,
    );
}

#[test]
fn logs_errors_field_bad_json() {
    case(
        "logs-errors-field-bad-json",
        &["logs", "errors", "--field", "nope", "--json"],
        2,
    );
}

#[test]
fn logs_errors_help() {
    case("logs-errors-help", &["logs", "errors", "--help"], 0);
}

#[test]
fn logs_errors_json() {
    case("logs-errors-json", &["logs", "errors", "--json"], 3);
}

#[test]
fn logs_errors_limit_bad_json() {
    case(
        "logs-errors-limit-bad-json",
        &["logs", "errors", "--limit", "x", "--json"],
        2,
    );
}

#[test]
fn logs_errors_samples_help() {
    case(
        "logs-errors-samples-help",
        &["logs", "errors", "samples", "--help"],
        0,
    );
}

#[test]
fn logs_errors_samples_json() {
    case(
        "logs-errors-samples-json",
        &["logs", "errors", "samples", "lantern-cove", "x", "--json"],
        3,
    );
}

#[test]
fn logs_errors_samples_text() {
    case(
        "logs-errors-samples-text",
        &["logs", "errors", "samples", "p", "g"],
        3,
    );
}

#[test]
fn logs_errors_severity_bad_json() {
    case(
        "logs-errors-severity-bad-json",
        &["logs", "errors", "--severity", "loud", "--json"],
        2,
    );
}

#[test]
fn logs_errors_text() {
    case("logs-errors-text", &["logs", "errors"], 3);
}

#[test]
fn logs_file_help() {
    case("logs-file-help", &["logs", "file", "--help"], 0);
}

#[test]
fn logs_file_json() {
    case("logs-file-json", &["logs", "file", "x", "--json"], 2);
}

#[test]
fn logs_file_path_only_json() {
    case(
        "logs-file-path-only-json",
        &[
            "logs",
            "file",
            "api",
            "--project",
            "lantern-cove",
            "--path-only",
            "--json",
        ],
        0,
    );
}

#[test]
fn logs_file_source_json() {
    case(
        "logs-file-source-json",
        &[
            "logs",
            "file:README.md",
            "--project",
            "lantern-cove",
            "--json",
        ],
        3,
    );
}

#[test]
fn logs_files_help() {
    case("logs-files-help", &["logs", "files", "--help"], 0);
}

#[test]
fn logs_files_json() {
    case("logs-files-json", &["logs", "files", "--json"], 2);
}

#[test]
fn logs_files_project_json() {
    case(
        "logs-files-project-json",
        &["logs", "files", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn logs_gcp_help() {
    case("logs-gcp-help", &["logs", "gcp", "--help"], 0);
}

#[test]
fn logs_gcp_json() {
    case("logs-gcp-json", &["logs", "gcp", "--json"], 3);
}

#[test]
fn logs_gcp_services_json() {
    case(
        "logs-gcp-services-json",
        &["logs", "gcp", "--services", "--json"],
        3,
    );
}

#[test]
fn logs_gcp_text() {
    case("logs-gcp-text", &["logs", "gcp"], 3);
}

#[test]
fn logs_help() {
    case("logs-help", &["logs", "--help"], 0);
}

#[test]
fn logs_json() {
    case("logs-json", &["logs", "x", "--json"], 3);
}

#[test]
fn logs_login_json() {
    case("logs-login-json", &["logs", "login", "--json"], 3);
}

#[test]
fn logs_modules_help() {
    case("logs-modules-help", &["logs", "modules", "--help"], 0);
}

#[test]
fn logs_modules_json() {
    case("logs-modules-json", &["logs", "modules", "--json"], 2);
}

#[test]
fn logs_modules_project_json() {
    case(
        "logs-modules-project-json",
        &["logs", "modules", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn logs_projects_help() {
    case("logs-projects-help", &["logs", "projects", "--help"], 0);
}

#[test]
fn logs_projects_json() {
    case("logs-projects-json", &["logs", "projects", "--json"], 3);
}

#[test]
fn logs_projects_denied() {
    let live = common::Live::new();
    live.tool("gcloud", "echo PERMISSION_DENIED >&2; exit 1\n");
    let reply = live.said(&["logs", "projects", "--json"], "", &[]);
    assert!(common::message(&reply).contains("request project access"));
    assert_eq!(reply["error"]["details"]["action"], "login");
}

#[test]
fn logs_projects_no_gcloud_text() {
    case("logs-projects-no-gcloud-text", &["logs", "projects"], 3);
}

#[test]
fn logs_query_field_json() {
    case(
        "logs-query-field-json",
        &["logs", "query", "x", "--field", "a=b", "--json"],
        3,
    );
}

#[test]
fn logs_query_help() {
    case("logs-query-help", &["logs", "query", "--help"], 0);
}

#[test]
fn logs_query_json() {
    case("logs-query-json", &["logs", "query", "x", "--json"], 3);
}

#[test]
fn logs_query_severity_bad_json() {
    case(
        "logs-query-severity-bad-json",
        &["logs", "query", "x", "--severity", "loud", "--json"],
        2,
    );
}

#[test]
fn logs_query_text() {
    case("logs-query-text", &["logs", "query", "x"], 3);
}

#[test]
fn logs_remove_help() {
    case("logs-remove-help", &["logs", "remove", "--help"], 0);
}

#[test]
fn logs_remove_json() {
    case(
        "logs-remove-json",
        &["logs", "remove", "README.md", "--json"],
        2,
    );
}

#[test]
fn logs_request_help() {
    case("logs-request-help", &["logs", "request", "--help"], 0);
}

#[test]
fn logs_request_json() {
    case("logs-request-json", &["logs", "request", "x", "--json"], 2);
}

#[test]
fn logs_session_conversation_json() {
    case(
        "logs-session-conversation-json",
        &[
            "logs",
            "session",
            "general",
            "--conversation",
            "nope1234",
            "--json",
        ],
        3,
    );
}

#[test]
fn logs_session_json() {
    case(
        "logs-session-json",
        &["logs", "session", "general", "--json"],
        2,
    );
}

#[test]
fn logs_session_source_json() {
    case(
        "logs-session-source-json",
        &["logs", "session:abcd1234", "--json"],
        3,
    );
}

#[test]
fn logs_setup_help() {
    case("logs-setup-help", &["logs", "setup", "--help"], 0);
}

#[test]
fn logs_setup_json() {
    case("logs-setup-json", &["logs", "setup", "--json"], 4);
}

#[test]
fn logs_setup_none_json() {
    case("logs-setup-none-json", &["logs", "setup", "--json"], 4);
}

#[test]
fn logs_setup_project_json() {
    case(
        "logs-setup-project-json",
        &[
            "logs",
            "setup",
            "--project",
            "tide-tables-123",
            "--env",
            "beta=resource.labels.cluster_name=\"beta\"",
            "--json",
        ],
        0,
    );
}

#[test]
fn logs_sources_help() {
    case("logs-sources-help", &["logs", "sources", "--help"], 0);
}

#[test]
fn logs_sources_json() {
    case("logs-sources-json", &["logs", "sources", "--json"], 2);
}

#[test]
fn logs_sources_no_profile_json() {
    case(
        "logs-sources-no-profile-json",
        &["--profile", "work", "logs", "sources", "nope", "--json"],
        3,
    );
}

#[test]
fn logs_sources_project_json() {
    case(
        "logs-sources-project-json",
        &["logs", "sources", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn logs_sources_unknown_json() {
    case(
        "logs-sources-unknown-json",
        &["logs", "sources", "nope", "--json"],
        3,
    );
}

#[test]
fn logs_star_help() {
    case("logs-star-help", &["logs", "star", "--help"], 0);
}

#[test]
fn logs_star_json() {
    case(
        "logs-star-json",
        &["logs", "star", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn logs_star_off_json() {
    case(
        "logs-star-off-json",
        &["logs", "star", "lantern-cove", "--off", "--json"],
        0,
    );
}

#[test]
fn logs_star_text() {
    case("logs-star-text", &["logs", "star", "tide-123"], 0);
}

#[test]
fn logs_tail_bad_json() {
    case(
        "logs-tail-bad-json",
        &["logs", "zzzz9999", "--tail", "x", "--json"],
        2,
    );
}

#[test]
fn logs_tail_unknown_json() {
    case(
        "logs-tail-unknown-json",
        &["logs", "b2c3d4e5", "--tail", "2", "--json"],
        3,
    );
}

#[test]
fn logs_unknown_json() {
    case("logs-unknown-json", &["logs", "b2c3d4e5", "--json"], 3);
}

#[test]
fn logs_views_export_help() {
    case(
        "logs-views-export-help",
        &["logs", "views", "export", "--help"],
        0,
    );
}

#[test]
fn logs_views_export_json() {
    case(
        "logs-views-export-json",
        &["logs", "views", "export", "x", "--json"],
        0,
    );
}

#[test]
fn logs_views_import_help() {
    case(
        "logs-views-import-help",
        &["logs", "views", "import", "--help"],
        0,
    );
}

#[test]
fn logs_views_import_json() {
    case(
        "logs-views-import-json",
        &["logs", "views", "import", "x", "--json"],
        3,
    );
}

#[test]
fn logs_views_import_metrics_help() {
    case(
        "logs-views-import-metrics-help",
        &["logs", "views", "import-metrics", "--help"],
        0,
    );
}

#[test]
fn logs_views_import_metrics_json() {
    case(
        "logs-views-import-metrics-json",
        &[
            "logs",
            "views",
            "import-metrics",
            "--project",
            "x",
            "--json",
        ],
        3,
    );
}

#[test]
fn logs_views_import_text() {
    case(
        "logs-views-import-text",
        &["logs", "views", "import", "nope.yaml"],
        3,
    );
}

#[test]
fn logs_volume_field_json() {
    case(
        "logs-volume-field-json",
        &["logs", "volume", "--field", "a=b", "--json"],
        3,
    );
}

#[test]
fn logs_volume_help() {
    case("logs-volume-help", &["logs", "volume", "--help"], 0);
}

#[test]
fn logs_volume_json() {
    case("logs-volume-json", &["logs", "volume", "--json"], 3);
}

#[test]
fn logs_volume_text() {
    case("logs-volume-text", &["logs", "volume"], 3);
}
