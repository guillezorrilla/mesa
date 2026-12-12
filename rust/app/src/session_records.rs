//! Session records as sessions/record/store.ts reads them: one `<id>.json` per session in the
//! profile's `sessions/`, each checked as record.ts's `SessionRecordSchema` checks it (its known
//! fields, unknown top-level ones stripped, then `recordRules`). A check is three-way: a record
//! reads, does not, or this cannot be sure (a file serde_json refuses, an integer past 2^53),
//! which is `None` for the original to read.

use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

/// `store.readable()`: the records that read, oldest first, with the count of those that do not.
pub fn scan(dir: &Path) -> Option<(Vec<Value>, usize)> {
    let mut records = Vec::new();
    let mut unreadable = 0;
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some((records, 0)),
        Err(_) => return None,
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.ok()?;
        let name = entry.file_name();
        // RECORD_FILE: ^[0-9a-z]{8}\.json$, a file (Dirent.isFile, links not followed).
        let Some(name) = name.to_str() else { continue };
        let Some(id) = name.strip_suffix(".json") else {
            continue;
        };
        if crate::profile::is_session_id(id) && entry.file_type().ok()?.is_file() {
            names.push(id.to_owned());
        }
    }
    // readdirSync's order (libuv sorts names), which the stable sort keeps for equal starts.
    names.sort();
    for id in names {
        match read(&dir.join(format!("{id}.json")), &id)? {
            Some(record) => records.push(record),
            None => unreadable += 1,
        }
    }
    records.sort_by(|a, b| text(a, "startedAt").cmp(text(b, "startedAt")));
    Some((records, unreadable))
}

/// `store.find(id)`: the record, `Ok(None)` for none (not an id, no file), `Err` when its file
/// does not read (find throws then); `None` when unsure.
pub fn find(dir: &Path, id: &str) -> Option<Result<Option<Value>, ()>> {
    if crate::profile::is_foreign_id(id) || !crate::profile::is_session_id(id) {
        return Some(Ok(None));
    }
    let file = dir.join(format!("{id}.json"));
    if !file.exists() {
        return Some(Ok(None));
    }
    Some(read(&file, id)?.map(Some).ok_or(()))
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

/// One record file: `Some(Some(record))` when it reads and holds `id`, `Some(None)` when not.
fn read(file: &Path, id: &str) -> Option<Option<Value>> {
    let bytes = fs::read(file).ok()?;
    let raw: Value = serde_json::from_str(&String::from_utf8_lossy(&bytes)).ok()?;
    let Value::Object(fields) = raw else {
        return Some(None);
    };
    if !record(&fields)? {
        return Some(None);
    }
    let known: Map<String, Value> = fields
        .into_iter()
        .filter(|(k, _)| FIELDS.contains(&k.as_str()))
        .collect();
    Some((known["id"] == id).then_some(Value::Object(known)))
}

const FIELDS: [&str; 54] = [
    "id",
    "kind",
    "project",
    "agent",
    "mode",
    "model",
    "effort",
    "backgroundId",
    "background",
    "agentSessionId",
    "view",
    "goal",
    "brief",
    "task",
    "automation",
    "parent",
    "about",
    "runFailure",
    "capture",
    "after",
    "pending",
    "name",
    "agentName",
    "nameAsked",
    "gitBranch",
    "unread",
    "seenAt",
    "workflowStatus",
    "progress",
    "adopted",
    "vaultMounted",
    "decisionsMounted",
    "cwd",
    "worktree",
    "setupSession",
    "setupWindow",
    "additional",
    "tmux",
    "startedAt",
    "endedAt",
    "finalReply",
    "archivedAt",
    "lastState",
    "lastOutput",
    "browserSelection",
    "context",
    "events",
    "from",
    "review",
    "handoffFrom",
    "resumedFrom",
    "resumedBy",
    "sleeping",
    "switching",
];

/// A check of one value: `Some(ok)`, or `None` when unsure.
type Check = fn(&Value) -> Option<bool>;

fn string(v: &Value) -> Option<bool> {
    Some(v.is_string())
}
fn yes(v: &Value) -> Option<bool> {
    Some(*v == Value::Bool(true))
}
fn boolean(v: &Value) -> Option<bool> {
    Some(v.is_boolean())
}
fn short(v: &Value) -> Option<bool> {
    Some(v.as_str().is_some_and(crate::profile::is_session_id))
}
fn iso(v: &Value) -> Option<bool> {
    Some(v.as_str().is_some_and(crate::schema::iso_datetime))
}
fn hex64(v: &Value) -> Option<bool> {
    Some(v.as_str().is_some_and(|s| {
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }))
}
fn strings(v: &Value) -> Option<bool> {
    Some(v.as_array().is_some_and(|a| a.iter().all(Value::is_string)))
}
fn one_of(v: &Value, options: &[&str]) -> Option<bool> {
    Some(v.as_str().is_some_and(|s| options.contains(&s)))
}
/// z.number(): any JSON number.
fn number(v: &Value) -> Option<bool> {
    Some(v.is_number())
}
/// z.number().int(): a safe integer; past 2^53 is unsure.
fn int(v: &Value) -> Option<bool> {
    let Some(n) = v.as_f64() else {
        return Some(false);
    };
    if n.abs() > 9_007_199_254_740_991.0 {
        return None;
    }
    Some(n.fract() == 0.0)
}
fn positive_int(v: &Value) -> Option<bool> {
    Some(int(v)? && v.as_f64()? > 0.0)
}

/// A z.strictObject: every key known, each required one there, each check passing.
fn strict(v: &Value, fields: &[(&str, bool, Check)]) -> Option<bool> {
    let Some(o) = v.as_object() else {
        return Some(false);
    };
    if o.keys()
        .any(|k| !fields.iter().any(|(name, _, _)| name == k))
    {
        return Some(false);
    }
    for (name, required, check) in fields {
        match o.get(*name) {
            None if *required => return Some(false),
            None => {}
            Some(value) if !check(value)? => return Some(false),
            Some(_) => {}
        }
    }
    Some(true)
}

/// `{path, branch, base?}`: a worktree.
fn worktree(v: &Value) -> Option<bool> {
    strict(
        v,
        &[
            ("path", true, string),
            ("branch", true, string),
            ("base", false, string),
        ],
    )
}

/// One of `events`: a discriminated union on `type`.
fn event(v: &Value) -> Option<bool> {
    let views = |v: &Value| one_of(v, &["terminal", "structured"]);
    let fields: &[(&str, bool, Check)] = match v.get("type").and_then(Value::as_str) {
        Some("send") => &[
            ("type", true, string),
            ("at", true, iso),
            ("chars", true, number),
            ("from", false, short),
        ],
        Some("exited") => &[
            ("type", true, string),
            ("at", true, iso),
            ("status", false, int),
            ("signal", false, string),
        ],
        Some("sent") => &[
            ("type", true, string),
            ("at", true, iso),
            ("chars", true, number),
            ("to", true, short),
        ],
        Some("review") => &[
            ("type", true, string),
            ("at", true, iso),
            ("id", true, hex64),
            ("source", true, hex64),
            ("revision", true, hex64),
            ("passage", true, string),
            ("comment", true, string),
            ("kind", false, |v| {
                one_of(v, &["response", "change", "browser", "notes"])
            }),
            ("notes", false, strings),
            ("path", false, string),
            ("baseKind", false, |v| one_of(v, &["HEAD", "index"])),
            ("base", false, string),
            ("staged", false, boolean),
            ("url", false, string),
            ("selector", false, string),
            ("status", true, |v| {
                one_of(v, &["pending", "delivered", "failed", "uncertain"])
            }),
            ("reason", false, string),
        ],
        Some("woke") => &[("type", true, string), ("at", true, iso)],
        Some("switched") => {
            return strict(
                v,
                &[
                    ("type", true, string),
                    ("at", true, iso),
                    ("to", true, |v| one_of(v, &["terminal", "structured"])),
                ],
            )
            .map(|ok| ok && views(&v["to"]) == Some(true));
        }
        Some("handoff") => &[
            ("type", true, string),
            ("at", true, iso),
            ("from", false, short),
            ("to", false, short),
            ("note", true, string),
        ],
        _ => return Some(false),
    };
    strict(v, fields)
}

/// The record's fields as SessionRecordFields checks them, then recordRules.
fn record(o: &Map<String, Value>) -> Option<bool> {
    let fields: &[(&str, bool, Check)] = &[
        ("id", true, short),
        ("kind", true, |v| {
            one_of(v, &["interactive", "run", "terminal"])
        }),
        ("project", true, string),
        ("agent", true, |v| {
            one_of(v, &["claude", "codex", "antigravity", "terminal"])
        }),
        ("mode", false, |v| one_of(v, &["plan"])),
        ("model", false, string),
        ("effort", false, string),
        ("backgroundId", false, |v| {
            Some(v.as_str().is_some_and(|s| {
                s.len() == 8
                    && s.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            }))
        }),
        ("background", false, yes),
        ("agentSessionId", false, string),
        ("view", false, |v| one_of(v, &["terminal", "structured"])),
        ("goal", false, string),
        ("brief", false, yes),
        ("task", false, string),
        ("automation", false, |v| {
            strict(
                v,
                &[
                    ("rule", true, |v| {
                        Some(
                            v.as_str()
                                .is_some_and(|s| (1..=80).contains(&s.encode_utf16().count())),
                        )
                    }),
                    ("run", true, |v| Some(v.as_str().is_some_and(ulid))),
                ],
            )
        }),
        ("parent", false, short),
        ("about", false, short),
        ("runFailure", false, string),
        ("capture", false, |v| {
            strict(
                v,
                &[
                    ("run", false, short),
                    ("at", true, iso),
                    ("state", true, |v| one_of(v, &["running", "done", "failed"])),
                    ("notes", false, strings),
                    ("receipt", false, string),
                    ("reason", false, string),
                    ("through", false, iso),
                    ("upTo", false, iso),
                ],
            )
        }),
        ("after", false, short),
        ("pending", false, |v| {
            strict(
                v,
                &[
                    ("branch", false, string),
                    ("base", false, string),
                    ("with", false, |v| {
                        Some(strings(v)? && v.as_array().is_some_and(|a| !a.is_empty()))
                    }),
                    ("claimedAt", false, iso),
                ],
            )
        }),
        ("name", false, string),
        ("agentName", false, string),
        ("nameAsked", false, string),
        ("gitBranch", false, string),
        ("unread", false, yes),
        ("seenAt", false, iso),
        ("workflowStatus", false, |v| {
            one_of(v, &["todo", "in-progress", "review", "done"])
        }),
        ("progress", false, |v| {
            strict(v, &[("text", true, string), ("at", true, iso)])
        }),
        ("adopted", false, yes),
        ("vaultMounted", false, yes),
        ("decisionsMounted", false, yes),
        ("cwd", false, string),
        ("worktree", false, worktree),
        ("setupSession", false, string),
        ("setupWindow", false, string),
        ("additional", false, |v| {
            let Some(list) = v.as_array() else {
                return Some(false);
            };
            if list.is_empty() {
                return Some(false);
            }
            for item in list {
                if !strict(
                    item,
                    &[("project", true, string), ("worktree", true, worktree)],
                )? {
                    return Some(false);
                }
            }
            Some(true)
        }),
        ("tmux", true, |v| {
            strict(
                v,
                &[
                    ("socket", true, string),
                    ("session", true, string),
                    ("window", true, string),
                ],
            )
        }),
        ("startedAt", true, iso),
        ("endedAt", false, iso),
        ("finalReply", false, |v| {
            if v.is_null() {
                Some(true)
            } else {
                strict(v, &[("text", true, string), ("at", true, iso)])
            }
        }),
        ("archivedAt", false, iso),
        ("lastState", true, |v| {
            strict(
                v,
                &[
                    ("state", true, |v| {
                        one_of(
                            v,
                            &[
                                "working",
                                "waiting-permission",
                                "waiting-question",
                                "idle",
                                "done",
                                "failed",
                                "queued",
                                "stopped",
                            ],
                        )
                    }),
                    ("confidence", true, |v| {
                        Some(v.as_f64().is_some_and(|c| (0.0..=1.0).contains(&c)))
                    }),
                    ("at", true, iso),
                    ("source", true, |v| {
                        one_of(
                            v,
                            &[
                                "hook",
                                "listing",
                                "tmux",
                                "tmux-hook",
                                "adapter",
                                "mesa",
                                "jev",
                                "clef",
                            ],
                        )
                    }),
                    ("basis", false, string),
                ],
            )
        }),
        ("lastOutput", false, string),
        ("browserSelection", false, |v| {
            strict(
                v,
                &[
                    ("source", true, hex64),
                    ("revision", true, hex64),
                    ("ownerPid", true, positive_int),
                    ("ownerSocket", false, string),
                ],
            )
        }),
        ("context", false, |v| {
            strict(
                v,
                &[
                    ("used", true, |v| Some(v.as_f64().is_some_and(|n| n >= 0.0))),
                    ("window", true, positive_int),
                    ("at", true, |v| Some(v.as_str().is_some_and(iso_offset))),
                    ("source", true, |v| one_of(v, &["transcript"])),
                    ("model", false, string),
                    ("effort", false, string),
                ],
            )
        }),
        ("events", true, |v| {
            let Some(list) = v.as_array() else {
                return Some(false);
            };
            for item in list {
                if !event(item)? {
                    return Some(false);
                }
            }
            Some(true)
        }),
        ("from", false, |v| {
            strict(
                v,
                &[
                    ("source", true, |v| {
                        one_of(
                            v,
                            &[
                                "jira",
                                "confluence",
                                "notion",
                                "clickup",
                                "linear",
                                "github",
                                "web",
                            ],
                        )
                    }),
                    ("id", true, string),
                    ("title", false, string),
                ],
            )
        }),
        ("review", false, |v| {
            strict(
                v,
                &[
                    ("pr", true, positive_int),
                    ("round", true, positive_int),
                    ("mode", true, |v| one_of(v, &["drafts", "post"])),
                    ("head", true, |v| {
                        Some(v.as_str().is_some_and(|s| {
                            (40..=64).contains(&s.len())
                                && s.bytes()
                                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                        }))
                    }),
                ],
            )
        }),
        ("handoffFrom", false, short),
        ("resumedFrom", false, string),
        ("resumedBy", false, string),
        ("sleeping", false, |v| strict(v, &[("at", true, string)])),
        ("switching", false, |v| strict(v, &[("at", true, string)])),
    ];
    for (name, required, check) in fields {
        match o.get(*name) {
            None if *required => return Some(false),
            None => {}
            Some(value) if !check(value)? => return Some(false),
            Some(_) => {}
        }
    }
    Some(rules(o))
}

/// record.ts `recordRules`.
fn rules(r: &Map<String, Value>) -> bool {
    let s = |k: &str| r.get(k).and_then(Value::as_str);
    let truthy = |k: &str| match r.get(k) {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::String(t)) => !t.is_empty(),
        Some(_) => true,
    };
    let agent = s("agent").unwrap_or_default();
    let terminal = agent == "terminal";
    let plan = matches!(agent, "claude" | "antigravity");
    let general = s("project") == Some("__mesa_general__");
    let additional_ok = match r.get("additional").and_then(Value::as_array) {
        None => true,
        Some(list) => {
            let projects: Vec<&str> = list.iter().filter_map(|a| a["project"].as_str()).collect();
            !general
                && truthy("worktree")
                && !projects.contains(&s("project").unwrap_or_default())
                && projects
                    .iter()
                    .enumerate()
                    .all(|(i, p)| !projects[..i].contains(p))
        }
    };
    (s("kind") == Some("terminal")) == terminal
        && (s("kind") != Some("terminal") || (!truthy("agentSessionId") && !truthy("goal")))
        && (s("mode") != Some("plan") || (!terminal && plan))
        && (!truthy("background") || agent == "claude")
        && (!truthy("backgroundId") || truthy("background"))
        && (!general || (s("cwd").is_some_and(|c| c.starts_with('/')) && !truthy("worktree")))
        && additional_ok
}

/// lib/ids.ts ULID: `[0-7]` then 25 Crockford characters.
fn ulid(id: &str) -> bool {
    const CROCKFORD: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    id.len() == 26
        && id.starts_with(|c: char| ('0'..='7').contains(&c))
        && id.chars().all(|c| CROCKFORD.contains(c))
}

/// `z.iso.datetime({ offset: true })`: Z or `+HH:MM` after the seconds.
fn iso_offset(s: &str) -> bool {
    if crate::schema::iso_datetime(s) {
        return true;
    }
    let Some((head, zone)) = s.len().checked_sub(6).map(|i| s.split_at(i)) else {
        return false;
    };
    let z = zone.as_bytes();
    let offset_ok = (z[0] == b'+' || z[0] == b'-')
        && z[1..3].iter().all(u8::is_ascii_digit)
        && z[3] == b':'
        && z[4..6].iter().all(u8::is_ascii_digit)
        && zone[1..3] < *"24"
        && zone[4..6] < *"60";
    offset_ok && crate::schema::iso_datetime(&format!("{head}Z"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn base() -> Value {
        json!({"id": "ab12cd34", "kind": "interactive", "project": "p", "agent": "claude",
            "tmux": {"socket": "s", "session": "x", "window": "w"},
            "startedAt": "2026-01-01T00:00:00.000Z",
            "lastState": {"state": "idle", "confidence": 1, "at": "2026-01-01T00:00:00Z", "source": "hook"},
            "events": []})
    }

    #[test]
    fn records_check_as_the_schema_does() {
        let check = |v: Value| record(v.as_object().unwrap());
        assert_eq!(check(base()), Some(true));
        let mut extra = base();
        extra["newField"] = json!(1);
        assert_eq!(check(extra), Some(true));
        let mut bad = base();
        bad["tmux"]["x"] = json!(1);
        assert_eq!(check(bad), Some(false));
        let mut codex_plan = base();
        codex_plan["agent"] = json!("codex");
        codex_plan["mode"] = json!("plan");
        assert_eq!(check(codex_plan), Some(false));
        let mut ev = base();
        ev["events"] = json!([{"type": "woke", "at": "2026-01-01T00:00:00Z"}, {"type": "nope"}]);
        assert_eq!(check(ev), Some(false));
        assert!(iso_offset("2026-01-01T00:00:00+05:30"));
        assert!(!iso_offset("2026-01-01T00:00:00+24:00"));
    }
}
