//! Temporary, never committed: a home for the picture walk, kept until `$WALK_DIR/stop` exists.
#[allow(dead_code)]
mod common;
use common::Live;
use common::company::{Company, SKILL, skill};
use serde_json::{Value, json};

#[test]
#[ignore]
fn walk() {
    let dir = std::env::var("WALK_DIR").unwrap();
    let mut company = Company::empty();
    company.write(&[
        ("library.yaml", "version: 1\nname: Lantern Cove\n"),
        (SKILL, &skill("Add 0.3 m.")),
    ]);
    company.git(&["commit", "-q", "-m", "Start the library"]);
    company.start = company.pushed();
    let live: &Live = &company.live;
    live.local_network();
    live.tool("open", "exit 0\n");
    live.tool("id", "echo 501\n");
    live.tool("gh", "case \"$*\" in\n  *rules/branches*) echo '[]' ;;\n  *protection*) echo '(HTTP 404)' >&2; exit 1 ;;\n  *graphql*) echo '{}' ;;\n  *repos/lantern-cove/library*) echo '{\"private\": true}' ;;\n  *) exit 1 ;;\nesac\n");
    for folder in ["Downloads", "Records/Mesa"] {
        std::fs::create_dir_all(live.home.join(folder)).unwrap();
    }
    let config = live
        .read(".mesa/default/config.yaml")
        .replace("  status: active", "  status: complete");
    live.write(".mesa/default/config.yaml", &config);
    let env: serde_json::Map<String, Value> = live
        .env()
        .into_iter()
        .map(|(k, v)| (k.to_owned(), json!(v.to_string_lossy())))
        .collect();
    let said = json!({"env": env, "cwd": live.cwd, "home": live.home, "managed": live.managed_file(),
        "link": company.invitation(&company.start)});
    std::fs::write(format!("{dir}/env.json"), said.to_string()).unwrap();
    for _ in 0..4 * 3600 {
        if std::path::Path::new(&dir).join("stop").exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}
