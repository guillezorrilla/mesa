//! `mesa decisions place` (core decisions/supervision.ts `boardPlacing` over
//! sessions/signals/placements.ts): the sessions the Board's looks want placed, claimed in the
//! profile's placements.json, each asked of the supervising model at the per-turn deadline, its
//! reply saved for the next look and logged in the Decision log.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::formats::js_json::{number, object_order, to_fixed};
use crate::shared::formats::schema::{iso_datetime, iso_ms};
use crate::shared::state::{Change, change_json, iso, now_ms};

const STATES: [(&str, &str); 6] = [
    (
        "working",
        "The agent is in the middle of a turn: running tools, thinking or streaming output.",
    ),
    (
        "waiting-permission",
        "The agent stopped to ask the human to approve a command, tool or file change.",
    ),
    (
        "waiting-question",
        "The agent asked the human a question and stopped for the answer.",
    ),
    (
        "idle",
        "The turn is over and the prompt is waiting for a new instruction.",
    ),
    ("done", "The agent program exited normally."),
    (
        "failed",
        "The agent program crashed or exited with an error.",
    ),
];
const ASKS_PER_HOUR: usize = 60;
const HOUR_MS: i64 = 3_600_000;
/** `2 * PER_TURN_MS`: an ask in flight longer was abandoned by a mesa that stopped. */
const ABANDONED_MS: i64 = 6_000;
/** PER_TURN_MS, in the seconds decisions/systemone.rs waits. */
const PER_TURN_S: u64 = 3;

fn model_id(provider: &str) -> &'static str {
    if provider == "clef" {
        "clef"
    } else {
        "jev-1.13.0"
    }
}

/// The supervision Choice with its site's wording (`siteQuestion`).
fn question() -> Value {
    let criteria: Map<String, Value> = STATES
        .iter()
        .map(|(s, c)| ((*s).to_owned(), json!(c)))
        .collect();
    json!({
        "kind": "Choice", "id": "state",
        "options": STATES.iter().map(|(s, _)| *s).collect::<Vec<_>>(),
        "instructions": "Which state is this coding agent session in, judging only by its screen?",
        "criteria": criteria,
    })
}

/// `supervisingModel`: the chosen model when it runs supervision automatically.
pub(crate) fn supervising(call: &Call) -> Option<Option<String>> {
    let (model, experimental) = crate::decisions::status::model_of(call)?;
    let on = model != "none"
        && crate::decisions::status::site_mode(&model, "supervision", experimental).0
            == "automatic";
    Some(on.then_some(model))
}

fn strict(v: &Value, keys: &[&str]) -> bool {
    v.as_object()
        .is_some_and(|m| m.keys().all(|k| keys.contains(&k.as_str())))
}
fn text_at(v: &Value, k: &str) -> bool {
    v[k].is_string()
}
fn opt(v: &Value, k: &str, ok: impl Fn(&Value) -> bool) -> bool {
    v.get(k).is_none_or(ok)
}
fn unit(x: &Value) -> bool {
    x.as_f64().is_some_and(|f| (0.0..=1.0).contains(&f))
}
fn state_name(x: &Value) -> bool {
    STATES.iter().any(|(s, _)| x == *s)
}
fn iso_text(x: &Value) -> bool {
    x.as_str().is_some_and(iso_datetime)
}

/// Whether `v` passes PlacementsSchema.
fn valid(v: &Value) -> bool {
    let Some(all) = v.as_object() else {
        return false;
    };
    all.values().all(|e| {
        let want = |w: &Value| {
            strict(w, &["key", "state", "project", "rules"])
                && text_at(w, "key")
                && text_at(w, "state")
                && opt(w, "project", Value::is_string)
                && opt(w, "rules", state_name)
        };
        let pending =
            |p: &Value| strict(p, &["key", "since"]) && text_at(p, "key") && iso_text(&p["since"]);
        let nonneg = |x: &Value| x.as_f64().is_some_and(|f| f >= 0.0);
        let ask = |a: &Value| {
            strict(
                a,
                &[
                    "model",
                    "margin",
                    "latencyMs",
                    "inputTokens",
                    "fallbackReason",
                ],
            ) && text_at(a, "model")
                && opt(a, "margin", unit)
                && opt(a, "latencyMs", nonneg)
                && opt(a, "inputTokens", nonneg)
                && opt(a, "fallbackReason", Value::is_string)
        };
        let placed = |p: &Value| {
            strict(p, &["state", "confidence", "source"])
                && state_name(&p["state"])
                && unit(&p["confidence"])
                && (p["source"] == "jev" || p["source"] == "clef")
        };
        let reply = |r: &Value| {
            strict(r, &["key", "at", "placed", "probabilities", "ask"])
                && text_at(r, "key")
                && iso_text(&r["at"])
                && opt(r, "placed", placed)
                && opt(r, "probabilities", |p| {
                    p.as_object().is_some_and(|m| m.values().all(unit))
                })
                && ask(&r["ask"])
        };
        strict(e, &["want", "pending", "reply", "asks"])
            && opt(e, "want", want)
            && opt(e, "pending", pending)
            && opt(e, "reply", reply)
            && e["asks"].as_array().is_some_and(|a| a.iter().all(iso_text))
    })
}

/// `v` with only `keys`, in that order (a strict object's output).
fn shaped(v: &Value, keys: &[&str], inner: &dyn Fn(&str, &Value) -> Value) -> Value {
    let mut out = Map::new();
    for k in keys {
        if let Some(x) = v.get(*k) {
            out.insert((*k).to_owned(), inner(k, x));
        }
    }
    Value::Object(out)
}

/// An entry as PlacementsSchema writes it.
fn entry_data(e: &Value) -> Value {
    shaped(e, &["want", "pending", "reply", "asks"], &|k, x| match k {
        "want" => shaped(x, &["key", "state", "project", "rules"], &|_, y| y.clone()),
        "pending" => shaped(x, &["key", "since"], &|_, y| y.clone()),
        "reply" => shaped(
            x,
            &["key", "at", "placed", "probabilities", "ask"],
            &|k, y| match k {
                "placed" => shaped(y, &["state", "confidence", "source"], &|_, z| z.clone()),
                "probabilities" => {
                    Value::Object(object_order(y.as_object().cloned().unwrap_or_default()))
                }
                "ask" => shaped(
                    y,
                    &[
                        "model",
                        "margin",
                        "latencyMs",
                        "inputTokens",
                        "fallbackReason",
                    ],
                    &|_, z| z.clone(),
                ),
                _ => y.clone(),
            },
        ),
        _ => x.clone(),
    })
}

fn recent(asks: &Value, now: i64) -> Vec<Value> {
    asks.as_array()
        .into_iter()
        .flatten()
        .filter(|a| {
            a.as_str()
                .and_then(iso_ms)
                .is_some_and(|t| now - t < HOUR_MS)
        })
        .cloned()
        .collect()
}

/// placementStore's `change`: the file changed by `f` under its lock; `None` when it does not
/// pass its schema (the original says why).
fn change<R>(file: &Path, f: impl FnOnce(&mut Map<String, Value>) -> R) -> Option<R> {
    change_json::<R, ()>(file, |now| {
        let mut all = match now {
            None => Map::new(),
            Some(v) if valid(v) => object_order(v.as_object().cloned().unwrap_or_default()),
            Some(_) => return Change::Original,
        };
        let result = f(&mut all);
        let out: Map<String, Value> = all
            .iter()
            .map(|(k, v)| (k.clone(), entry_data(v)))
            .collect();
        Change::Next(Value::Object(out), result)
    })?
    .ok()
}

/// placementStore's `look` of session `id`: records what it wants placed (`want`), or that it
/// wants nothing, and gives the reply saved for that key, if any. Read without the lock when
/// nothing changes; a file that does not read, or a held lock, leaves the look with the rules.
pub(crate) fn look(file: &Path, id: &str, want: Option<&Value>) -> Option<Value> {
    let all = match crate::shared::state::read_json(file)? {
        Some(all) if !valid(&all) => return None,
        all => all,
    };
    let entry = all.as_ref().and_then(|a| a.get(id));
    let key = want.map(|w| &w["key"]);
    let ready = entry
        .and_then(|e| e.get("reply"))
        .filter(|r| key.is_some_and(|k| r["key"] == *k))
        .cloned();
    if entry.and_then(|e| e.get("want")).map(|w| &w["key"]) == key {
        return ready;
    }
    change(file, |all| {
        let current = all.get(id).cloned().unwrap_or_else(|| json!({"asks": []}));
        let mut next = match want {
            Some(want) => {
                let mut next = current;
                next["want"] = want.clone();
                next
            }
            None => {
                let mut next = json!({"asks": current["asks"]});
                if let Some(pending) = current.get("pending") {
                    next["pending"] = pending.clone();
                }
                next
            }
        };
        let asks = recent(&next["asks"], now_ms());
        if next.get("want").is_some() || next.get("pending").is_some() || !asks.is_empty() {
            next["asks"] = Value::Array(asks);
            all.insert(id.to_owned(), next);
        } else {
            all.shift_remove(id);
        }
    })?;
    ready
}

/// What a look wants the model to place (supervision.ts `wantOf`): the bounded screen, under its
/// cache key (the session, a hash of the screen sent, the model id and the policy), with the
/// session's project and the state the rules read from that screen, else the one it keeps.
pub(crate) fn want_of(found: &Value, agent: &str, tail: &str, provider: &str) -> Option<Value> {
    use sha2::{Digest, Sha256};
    let screen: Vec<char> = tail.trim_end().chars().collect();
    let screen: String = screen[screen.len().saturating_sub(1_400)..]
        .iter()
        .collect();
    let state = format!("Agent: {agent}\nScreen tail:\n{screen}");
    let hash: String = Sha256::digest(state.as_bytes())
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect();
    let key = format!(
        "{}:{hash}:{}:supervision-1",
        found["id"].as_str()?,
        model_id(provider)
    );
    let rules = crate::agents::reading::screen::state(agent, tail)
        .or(found["lastState"]["state"].as_str())?;
    Some(json!({"key": key, "state": state, "project": found["project"], "rules": rules}))
}

/// `claim`: every wanted key with no reply and no live ask, as (id, want, budget reply).
fn claim(file: &Path, model: &str) -> Option<Vec<(String, Value, Option<Value>)>> {
    let now = now_ms();
    change(file, |all| {
        let mut claims = Vec::new();
        let ids: Vec<String> = all.keys().cloned().collect();
        for id in ids {
            let entry = all[&id].clone();
            let want = entry.get("want").cloned();
            let live = entry
                .get("pending")
                .filter(|p| {
                    p["since"]
                        .as_str()
                        .and_then(iso_ms)
                        .is_some_and(|t| now - t < ABANDONED_MS)
                })
                .cloned();
            let asks = recent(&entry["asks"], now);
            let mut next = entry.as_object().cloned().unwrap_or_default();
            next.remove("pending");
            next.insert("asks".into(), json!(asks));
            if let Some(p) = &live {
                next.insert("pending".into(), p.clone());
            }
            if let Some(w) = want
                .as_ref()
                .filter(|w| live.is_none() && entry["reply"]["key"] != w["key"])
            {
                let at = iso(now);
                if asks.len() >= ASKS_PER_HOUR {
                    let why = format!("budget reached: {ASKS_PER_HOUR} asks in the last hour");
                    let reply = json!({"key": w["key"], "at": at, "ask": {"model": model, "fallbackReason": why}});
                    claims.push((id.clone(), w.clone(), Some(reply.clone())));
                    next.insert("reply".into(), reply);
                } else {
                    claims.push((id.clone(), w.clone(), None));
                    next.insert("pending".into(), json!({"key": w["key"], "since": at}));
                    let mut more = asks.clone();
                    more.push(json!(at));
                    next.insert("asks".into(), json!(more));
                }
            }
            let left = recent(&next["asks"], now);
            if next.contains_key("want") || next.contains_key("pending") || !left.is_empty() {
                next.insert("asks".into(), json!(left));
                all.insert(id, Value::Object(next));
            } else {
                all.remove(&id);
            }
        }
        claims
    })
}

/// `settle`: the ask for `key` ended; `reply` saved while a look still wants that key.
fn settle(file: &Path, id: &str, key: &Value, reply: Option<&Value>) -> Option<bool> {
    change(file, |all| {
        let Some(entry) = all.get(id).cloned() else {
            return false;
        };
        let mut mine = entry.as_object().cloned().unwrap_or_default();
        if entry["pending"]["key"] == *key {
            mine.remove("pending");
        }
        let saved = reply.is_some() && entry["want"]["key"] == *key;
        if let (true, Some(r)) = (saved, reply) {
            mine.insert("reply".into(), r.clone());
        }
        all.insert(id.to_owned(), Value::Object(mine));
        saved
    })
}

/// supervision.ts `ask`: the reply to one claimed screen.
fn ask(
    call: &Call,
    config: Option<&Value>,
    provider: &str,
    key: &Value,
    state: &Value,
) -> Option<Value> {
    let decision =
        crate::decisions::decide::ask_unruled(call, config, state, &[question()], PER_TURN_S)?;
    let mut asked = json!({"model": decision.get("model").cloned().unwrap_or(json!(model_id(provider))), "latencyMs": decision["latencyMs"]});
    if let Some(t) = decision.get("inputTokens") {
        asked["inputTokens"] = t.clone();
    }
    let reply = json!({"key": key, "at": decision["at"]});
    let answer = &decision["answers"][0];
    if decision["backend"] != provider || answer["kind"] != "Choice" {
        asked["fallbackReason"] = decision
            .get("fallbackReason")
            .cloned()
            .unwrap_or(json!("no answer"));
        let mut r = reply;
        r["ask"] = asked;
        return Some(r);
    }
    let m = crate::decisions::evaluate::margin(answer);
    let accept_at = crate::decisions::status::accept_at(provider, "supervision");
    let mut r = reply;
    r["probabilities"] = answer["probabilities"].clone();
    asked["margin"] = number(m);
    if m < accept_at {
        asked["fallbackReason"] = json!(format!(
            "abstained: margin {} below {}",
            to_fixed(m, 3),
            crate::shared::formats::js_json::compact(&number(accept_at))
        ));
    } else {
        let state = answer["answer"].as_str().unwrap_or_default();
        let confidence = answer["probabilities"]
            .get(state)
            .cloned()
            .unwrap_or(json!(0));
        r["placed"] = json!({"state": state, "confidence": confidence, "source": provider});
    }
    r["ask"] = asked;
    Some(r)
}

/// `placementEntry`: the Decision log's line for a saved reply.
fn entry(id: &str, want: &Value, reply: &Value, provider: &str) -> Map<String, Value> {
    let placed = reply.get("placed");
    let rules = want.get("rules").cloned().unwrap_or(Value::Null);
    let status = if placed.is_some() {
        "accepted"
    } else if reply.get("probabilities").is_some() {
        "abstained"
    } else {
        "unavailable"
    };
    let mut line = json!({
        "site": "supervision", "session": id,
        "project": want.get("project").cloned().unwrap_or(Value::Null),
        "question": "What state is this session in?",
        "rules": rules,
        "answer": placed.map_or(rules.clone(), |p| p["state"].clone()),
        "by": provider, "status": status,
        "changed": placed.is_some_and(|p| p["state"] != rules),
    });
    for (from, k) in [
        (&reply["ask"], "margin"),
        (reply, "probabilities"),
        (&reply["ask"], "latencyMs"),
    ] {
        if let Some(v) = from.get(k) {
            line[k] = v.clone();
        }
    }
    line.as_object().cloned().unwrap_or_default()
}

/// placementStore's `change` that changed nothing, as core throws it: PlacementsSchema's
/// invalid_config for a file that does not pass it, else changeJson's own.
fn unchanged(file: &Path) -> Failure {
    match crate::shared::state::read_json(file) {
        Some(Some(all)) if !valid(&all) => {
            let message = format!("{}: (root): Invalid input", file.display());
            Failure::new("invalid_config", message)
        }
        _ => crate::profile::prompts::change_failure(file, "placements"),
    }
}

/// `mesa decisions place`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(placed(call).unwrap_or_else(|f| f.answer(call.json)))
}

/// `boardPlacing` and the CLI's answer.
fn placed(call: &Call) -> Result<ExitCode, Failure> {
    let json = call.json;
    // model_of reads configIfAny, which never fails.
    let Some(provider) = supervising(call).flatten() else {
        return Ok(say_data(json, &json!({"placed": []}), "nothing to place"));
    };
    let file = std::path::PathBuf::from(crate::profile::context::path_of(call, "placements"));
    let logs = crate::profile::context::path_of(call, "decisionLog");
    let config_file = crate::profile::context::path_of(call, "config");
    // configIfAny: a config that does not read is none.
    let config = crate::profile::config::load(Path::new(&config_file)).flatten();
    if let Ok(text) = std::fs::read_to_string(&file)
        && matches!(crate::shared::formats::js_json::parse(&text), Some(None))
    {
        let message = format!("{}: placements is not valid JSON", file.display());
        return Err(Failure::new("invalid_config", message));
    }
    let claims = claim(&file, model_id(&provider)).ok_or_else(|| unchanged(&file))?;
    let asked: Vec<Option<Value>> = std::thread::scope(|s| {
        let handles: Vec<_> = claims
            .iter()
            .map(|(_, want, refused)| {
                let config = config.as_ref();
                let provider = provider.as_str();
                s.spawn(move || match refused {
                    Some(r) => Some(r.clone()),
                    None => ask(call, config, provider, &want["key"], &want["state"]),
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().ok().flatten())
            .collect()
    });
    let profile = crate::profile::context::current(call);
    let key_name = if provider == "clef" {
        "cloudflare"
    } else {
        "typesafe"
    };
    let mut placed = Vec::new();
    for ((id, want, refused), reply) in claims.iter().zip(asked) {
        let key = &want["key"];
        let reply = reply.ok_or_else(|| {
            Failure::internal(format!(
                "the {provider} model's reply for session {id} did not read"
            ))
        })?;
        if refused.is_some() {
            placed.push(json!({"id": id, "key": key, "saved": reply}));
            continue;
        }
        let stale = if supervising(call).flatten().as_deref() != Some(provider.as_str()) {
            Some("the model was switched")
        } else {
            match crate::profile::keyed::read_key(&profile, key_name) {
                Some(Ok(Some(_))) => None,
                Some(Ok(None)) => Some("the key was removed"),
                Some(Err(message)) => return Err(Failure::internal(message)),
                None => {
                    let message = format!("the {key_name} key could not be read");
                    return Err(Failure::internal(message));
                }
            }
        };
        if let Some(why) = stale {
            settle(&file, id, key, None).ok_or_else(|| unchanged(&file))?;
            placed.push(json!({"id": id, "key": key, "dropped": why}));
            continue;
        }
        if !settle(&file, id, key, Some(&reply)).ok_or_else(|| unchanged(&file))? {
            placed.push(json!({"id": id, "key": key, "dropped": "the screen changed"}));
            continue;
        }
        crate::decisions::log::append(Path::new(&logs), entry(id, want, &reply, &provider));
        placed.push(json!({"id": id, "key": key, "saved": reply}));
    }
    let rows: Vec<Vec<String>> = placed
        .iter()
        .map(|p| {
            let id = p["id"].as_str().unwrap_or_default().to_owned();
            let said = match (p.get("dropped"), &p["saved"]["placed"]) {
                (Some(d), _) => format!("dropped: {}", d.as_str().unwrap_or_default()),
                (None, Value::Object(pl)) => format!(
                    "{} ({})",
                    pl["state"].as_str().unwrap_or_default(),
                    pl["source"].as_str().unwrap_or_default()
                ),
                (None, _) => format!(
                    "rules: {}",
                    p["saved"]["ask"]["fallbackReason"]
                        .as_str()
                        .unwrap_or_default()
                ),
            };
            vec![id, said]
        })
        .collect();
    let text = if rows.is_empty() {
        "nothing to place".to_owned()
    } else {
        let refs: Vec<Vec<&str>> = rows
            .iter()
            .map(|r| r.iter().map(String::as_str).collect())
            .collect();
        crate::cli::columns::columns(&refs).join("\n")
    };
    Ok(say_data(json, &json!({"placed": placed}), &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_saves_its_want_and_takes_the_reply_for_that_screen() {
        let dir = std::env::temp_dir().join(format!("mesa-placements-{}", std::process::id()));
        let file = dir.join("placements.json");
        let found = json!({"id": "abcd1234", "project": "demo", "lastState": {"state": "working"}});
        let want = want_of(&found, "claude", "some screen\n\n", "jev").unwrap();
        assert_eq!(want["state"], "Agent: claude\nScreen tail:\nsome screen");
        assert!(
            want["key"]
                .as_str()
                .unwrap()
                .ends_with(":jev-1.13.0:supervision-1")
        );
        assert_eq!(look(&file, "abcd1234", Some(&want)), None);
        let saved = crate::shared::state::read_json(&file).unwrap().unwrap();
        assert_eq!(saved["abcd1234"]["want"]["key"], want["key"]);
        // A reply for that key comes back; a look that wants nothing drops the want.
        let mut all = saved.clone();
        all["abcd1234"]["reply"] = json!({"key": want["key"], "at": "2026-01-01T00:00:00.000Z",
            "placed": {"state": "idle", "confidence": 0.9, "source": "jev"}, "ask": {"model": "jev-1.13.0"}});
        std::fs::write(&file, all.to_string()).unwrap();
        assert_eq!(
            look(&file, "abcd1234", Some(&want)).unwrap()["placed"]["state"],
            "idle"
        );
        assert_eq!(look(&file, "abcd1234", None), None);
        let after = crate::shared::state::read_json(&file).unwrap().unwrap();
        assert!(after.get("abcd1234").is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn placements_pass_the_schema_as_zod_passes_them() {
        assert!(valid(&json!({"a": {"asks": []}})));
        assert!(!valid(&json!({"a": {}})));
        assert!(!valid(&json!({"a": {"asks": [], "x": 1}})));
        assert!(!valid(
            &json!({"a": {"asks": [], "want": {"key": "k", "state": "s", "rules": "busy"}}})
        ));
        assert_eq!(question()["options"][5], "failed");
    }
}
