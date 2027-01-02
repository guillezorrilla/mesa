//! Only the fields needed by Work, without prompts, provider content or action results.

use std::path::Path;

use serde_json::{Value, json};

use super::command;
use crate::automations::{manual, rules, scheduler};
use crate::cli::dispatch::Call;

pub(super) fn answer(call: &Call, asked: &Value) -> Option<Result<Value, String>> {
    let name = asked["name"].as_str().unwrap_or_default();
    let revision = asked["revision"].as_str().unwrap_or_default();
    Some(match asked["method"].as_str()? {
        "automations" => list(call),
        "automation-set" => {
            let verb = if asked["enabled"] == true {
                "enable"
            } else {
                "disable"
            };
            super::run(
                call,
                &["automations", verb],
                &[name],
                &[("revision", revision)],
            )
            .map(|_| json!({}))
            .map_err(|e| crate::sessions::host::client::js_string(&e["message"]))
        }
        "automation-run" => {
            let mut words = vec!["automations", "run", "--revision", revision];
            if asked["yes"] == true {
                words.push("--yes");
            }
            super::run(call, &words, &[name], &[("via", "phone")])
                .map(|_| json!({}))
                .map_err(|e| crate::sessions::host::client::js_string(&e["message"]))
        }
        _ => return None,
    })
}

fn list(call: &Call) -> Result<Value, String> {
    let rules = command(call, &["automations", "list"], &[])?;
    let path = crate::profile::context::path_of(call, "automationState");
    let ledger = scheduler::ledger(Path::new(&path)).map_err(|e| e.message)?;
    let runs = ledger["runs"].as_array().ok_or("Missing runs")?;
    let rows: Vec<_> = rules
        .as_array()
        .ok_or("Missing rules")?
        .iter()
        .map(|rule| row(rule, runs))
        .collect();
    Ok(json!({"rules": rows, "installed": ledger["installed"]}))
}

fn at(run: &Value) -> &str {
    run["startedAt"]
        .as_str()
        .or_else(|| run["trigger"]["at"].as_str())
        .unwrap_or_default()
}

fn row(rule: &Value, runs: &[Value]) -> Value {
    let mut history: Vec<_> = runs
        .iter()
        .rev()
        .filter(|r| {
            r["rule"]["name"] == rule["name"]
                && (r["rule"]["project"] == rule["project"]
                    || (crate::bots::advisor::advises::review_rule(rule)
                        && r["rule"]["bot"] == rule["bot"]
                        && r["rule"]["when"] == "pr"))
        })
        .collect();
    history.sort_by_key(|&r| std::cmp::Reverse(at(r)));
    let history: Vec<_> = history
        .into_iter()
        .take(10)
        .map(|r| {
            json!({"id": r["id"], "status": r["status"],
            "at": at(r), "phone": r["via"] == "phone"})
        })
        .collect();
    let run = manual::preview(rule, runs);
    json!({"name": rule["name"], "revision": rules::revision(rule), "enabled": rule["enabled"], "agent": rule["agent"],
        "when": crate::automations::words::when_words(rule), "runs": history, "run": run})
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, fs, os::unix::process::CommandExt, process::Command};

    #[test]
    fn phone_run_of_an_off_schedule_keeps_the_project_block_and_phone_receipt() {
        // The CLI reads HOME. Isolate it from every other test and the person's profile.
        if env::var_os("MESA_PHONE_TEST_HOME").is_none() {
            let dir = env::temp_dir().join(crate::shared::state::uuid().unwrap());
            fs::create_dir(&dir).unwrap();
            let status = Command::new(env::current_exe().unwrap())
                // Use the real worker entry point inside this isolated test binary.
                .arg0("mesa-automation-phone")
                .env_clear()
                .env("HOME", &dir)
                .env("MESA_PHONE_TEST_HOME", &dir)
                .args([
                    "--exact",
                    std::thread::current().name().unwrap(),
                    "--nocapture",
                ])
                .status()
                .unwrap();
            fs::remove_dir_all(dir).unwrap();
            assert!(status.success());
            return;
        }
        let home = std::path::PathBuf::from(env::var_os("MESA_PHONE_TEST_HOME").unwrap());
        assert_eq!(env::var_os("HOME").unwrap(), home);
        let root = home.join(".mesa/default");
        let vault = home.join("notes");
        fs::create_dir(home.join(".mesa")).unwrap();
        fs::create_dir(&root).unwrap();
        fs::create_dir(&vault).unwrap();
        fs::write(
            root.join("config.yaml"),
            format!("vault: {}\n", vault.display()),
        )
        .unwrap();
        fs::write(
            root.join("automations.yaml"),
            "- name: Tide
  project: harbor
  when: cron
  cron: '0 9 * * *'
  run: send
  session: abcdefgh
  prompt: DROP TABLE tides
  guardrail: ask
",
        )
        .unwrap();
        let call = Call {
            name: "phone serve".into(),
            args: vec![],
            values: crate::cli::args::Parsed::of(vec![]),
            json: true,
        };
        let ask = |data| {
            let request = crate::phone::protocol::rpc::call(&data).unwrap();
            crate::phone::answer::answer(&call, &Default::default(), &request)
        };
        let read = || ask(json!({"method":"automations"})).unwrap()["rules"][0].clone();
        assert_eq!(
            ask(json!({"method":"automations"})).unwrap()["installed"],
            false
        );
        let toggle = |rule: &Value, enabled| {
            ask(
                json!({"method":"automation-set","name":"Tide","enabled":enabled,"revision":rule["revision"]}),
            )
        };
        let file = root.join("automations.yaml");
        let original = read();
        assert_eq!(original["enabled"], true);
        let replaced = fs::read_to_string(&file).unwrap().replace("tides", "waves");
        fs::write(&file, &replaced).unwrap();
        assert!(toggle(&original, false).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), replaced);
        toggle(&read(), false).unwrap();
        let row = read();
        assert_eq!(row["enabled"], false);
        assert_eq!(row["when"], "Every day at 9:00 AM");
        assert!(!row.to_string().contains("DROP"));
        let run = |yes| {
            ask(
                json!({"method":"automation-run","name":"Tide","revision":row["run"]["revision"],"yes":yes}),
            )
        };
        assert!(run(false).is_err());
        assert_eq!(read()["runs"], json!([]));
        run(true).unwrap();
        let last = read();
        assert_eq!(last["runs"][0]["status"], "failed");
        assert_eq!(last["runs"][0]["phone"], true);
        // Reusing the name in another project carries neither the history nor permission to enable.
        let moved = fs::read_to_string(&file)
            .unwrap()
            .replace("harbor", "inlet");
        fs::write(&file, &moved).unwrap();
        assert!(toggle(&last, true).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), moved);
        assert_eq!(read()["runs"], json!([]));
        toggle(&read(), true).unwrap();
        assert_eq!(read()["enabled"], true);
        let receipts = crate::receipts::store::list(&vault).unwrap();
        let receipt = receipts
            .iter()
            .find(|r| r.kind.as_deref() == Some("automation"))
            .unwrap();
        assert_eq!(receipt.status, "blocked");
        assert_eq!(receipt.fields["inputs"]["via"], "phone");
        let rule = &receipt.fields["inputs"]["automation"]["rule"];
        let history = (1..=12)
            .map(|n| {
                json!({"id": n, "rule": {"name": rule},
            "startedAt": format!("2026-01-{n:02}T09:00:00Z"), "status":"done"})
            })
            .collect::<Vec<_>>();
        let recent = super::row(&json!({"name":"Tide"}), &history);
        assert_eq!(recent["runs"].as_array().unwrap().len(), 10);
        assert_eq!(recent["runs"][0]["id"], 12);
        assert_eq!(recent["runs"][9]["id"], 3);
    }
}
