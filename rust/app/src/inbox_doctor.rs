//! Doctor's findings in the profile's inbox (notifications/inbox.ts `recordDoctor`, inbox-items.ts
//! `doctorFindings`, inbox-store.ts `merge`): one notice per fix a hint names, one per other finding,
//! each keeping the time it was first seen. A state file this port does not read as core would
//! goes to the original.

use std::path::Path;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

/// INBOX_FIXES, each with what its notice says (FIXES).
const FIXES: [(&str, &str, &str); 3] = [
    (
        "hooks install",
        "Session hooks are not enabled",
        "Mesa can't tell when a coding agent needs you or finishes a turn.",
    ),
    (
        "hooks update",
        "Session hooks need an update",
        "Your coding agents run Mesa's older hooks, so sessions can miss its tracking and advice.",
    ),
    (
        "vault init",
        "Vault is not set up",
        "Sessions can't save notes, decisions, or receipts until it is laid out.",
    ),
];

/// `doctorFindings`: the checks not ok, grouped by the fix their hint names.
pub fn findings(checks: &[Value]) -> Option<Vec<Map<String, Value>>> {
    let found: Vec<&Value> = checks.iter().filter(|c| c["status"] != "ok").collect();
    let hint = |c: &Value| c["hint"].as_str().unwrap_or_default().to_string();
    let update = found
        .iter()
        .any(|c| hint(c) == crate::doctor::HOOKS_UPDATE_HINT);
    // key, name, fix, checks
    let mut groups: Vec<(String, String, Option<usize>, Vec<&Value>)> = Vec::new();
    for check in found {
        let named = FIXES
            .iter()
            .position(|(fix, _, _)| hint(check).contains(&format!("`mesa {fix}`")));
        let fix = if named == Some(0) && update {
            Some(1)
        } else {
            named
        };
        let key = match fix {
            Some(i) => FIXES[i].0.to_string(),
            None => format!("check:{}", check["name"].as_str()?),
        };
        match groups.iter_mut().find(|g| g.0 == key) {
            Some(group) => group.3.push(check),
            None => {
                let name = match fix {
                    Some(i) => FIXES[i].1.to_string(),
                    None => check["name"].as_str()?.to_string(),
                };
                groups.push((key, name, fix, vec![check]));
            }
        }
    }
    let mut out = Vec::new();
    for (_, name, fix, checks) in groups {
        let failed = checks.iter().any(|c| c["status"] == "fail");
        let first = checks.first()?;
        let mut finding = Map::new();
        finding.insert("name".into(), json!(name));
        finding.insert("status".into(), json!(if failed { "fail" } else { "warn" }));
        let detail = match fix {
            Some(i) => FIXES[i].2.to_string(),
            None => hint(first),
        };
        finding.insert("detail".into(), json!(detail));
        if let Some(i) = fix {
            finding.insert("fix".into(), json!(FIXES[i].0));
        }
        let keyed = match fix {
            Some(_) => json!([name, failed]),
            None => json!([name, first["status"]]),
        };
        let digest = Sha256::digest(keyed.to_string().as_bytes());
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        finding.insert("fingerprint".into(), json!(hex[..20]));
        out.push(finding);
    }
    Some(out)
}

/// `recordDoctor`: the findings written to the inbox state `file`, under its lock.
pub fn record(file: &Path, checks: &[Value]) -> Option<()> {
    let findings = findings(checks)?;
    let now = crate::state::now_iso();
    let changed = crate::state::change_json::<(), ()>(file, |current| {
        if current.is_some() {
            return crate::state::Change::Original;
        }
        // DoctorFindingSchema's order: at, name, status, fingerprint, detail, fix.
        let doctor: Vec<Value> = findings
            .iter()
            .map(|f| {
                let mut entry = Map::new();
                entry.insert("at".into(), json!(now));
                for key in ["name", "status", "fingerprint", "detail", "fix"] {
                    if let Some(value) = f.get(key) {
                        entry.insert(key.into(), value.clone());
                    }
                }
                Value::Object(entry)
            })
            .collect();
        let next = json!({
            "read": [], "cleared": [], "delivered": [], "pushed": [], "items": [], "offsets": {},
            "doctor": doctor, "startedAt": now,
            // seeVersion's first write: a fresh profile's version, with no release notices.
            "seenVersion": crate::table::table().version, "releases": [],
        });
        crate::state::Change::Next(next, ())
    })?;
    changed.ok()
}
