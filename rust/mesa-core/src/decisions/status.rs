//! `mesa decisions status` (cli decisions/session.ts over service.ts `status`): a session's
//! decision assistance, each request site's mode (site-mode.ts `siteMode`), its acceptance
//! threshold (sites.ts ACCEPT_AT) and what it measured (measured.ts), the deadlines, its ready
//! answers and recent use.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, say_data};
use crate::shared::formats::js_json::number;

/// request.ts REQUEST_SITES.
pub const REQUEST_SITES: [&str; 3] = ["relevance", "next-step", "evidence"];

/// sites.ts ACCEPT_AT: each model's threshold on margin, per site.
pub fn accept_at(model: &str, site: &str) -> f64 {
    match (model, site) {
        ("jev", "supervision") => 0.724,
        ("jev", "relevance") => 0.813,
        ("jev", "next-step") => 0.6,
        ("jev", "evidence") => 0.8,
        ("clef", "supervision") => 0.762,
        ("clef", "next-step") => 0.684,
        ("clef", "evidence") => 0.509,
        _ => 0.5,
    }
}

/// measured.ts PAIRED_ARMS: (runs, successes, wallMs) with the model's advice on, and off.
fn paired_arms(model: &str, site: &str) -> Option<[(f64, f64, f64); 2]> {
    const OFF: (f64, f64, f64) = (12.0, 0.0, 291_953.0);
    match (model, site) {
        ("clef", "relevance") => Some([(12.0, 12.0, 221_507.0), OFF]),
        ("clef", "supervision") => Some([(12.0, 8.0, 1_504_694.0), (12.0, 6.0, 2_017_195.0)]),
        _ => None,
    }
}

/// paired.ts `armTotals` and `armsVerdict`'s pass.
fn paired(model: &str, site: &str) -> Option<Value> {
    let [on, off] = paired_arms(model, site)?;
    let per = |(_, s, w): (f64, f64, f64)| (s != 0.0).then_some(w / s);
    let arm = |a: (f64, f64, f64)| json!({"runs": number(a.0), "successes": number(a.1), "wallMs": number(a.2), "msPerSuccess": per(a).map_or(Value::Null, number)});
    let time = |a| per(a).unwrap_or(f64::INFINITY);
    let pass = on.1 >= off.1
        && time(on) <= time(off) * 1.1
        && (on.1 >= off.1 + 1.0 || (per(on).is_some() && time(on) <= time(off) * 0.9));
    Some(json!({"on": arm(on), "off": arm(off), "pass": pass}))
}

/// measured.ts QUALITY: accepted and right of 30 held-out cases.
fn quality(model: &str, site: &str) -> Value {
    let (accepted, right) = match (model, site) {
        ("jev" | "clef", "supervision") => (30, 30),
        ("jev" | "clef", "relevance") => (27, 27),
        ("jev", "evidence") => (28, 28),
        ("clef", "evidence") => (26, 25),
        _ => (29, 29),
    };
    json!({"n": 30, "accepted": accepted, "right": right})
}

/// `siteMeasure`.
fn measure(model: &str, site: &str) -> Value {
    let mut out = json!({"quality": quality(model, site)});
    if let Some(p) = paired(model, site) {
        out["paired"] = p;
    }
    out
}

/// sites.ts PASSED_GATE: the sites each model passed the quality gate at (every site, for both).
fn passed_gate(_model: &str, _site: &str) -> bool {
    true
}

/// site-mode.ts `siteMode`: (mode, experimental).
pub fn site_mode(model: &str, site: &str, experimental: bool) -> (&'static str, bool) {
    if model == "none" {
        return ("off", false);
    }
    let passed = passed_gate(model, site);
    if passed && paired(model, site).is_some_and(|p| p["pass"] == true) {
        return ("automatic", false);
    }
    if passed && experimental {
        return ("automatic", true);
    }
    if site == "supervision" {
        return ("off", false);
    }
    ("on-demand", !passed)
}

/// `Math.round` of a non-negative number.
fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// measured.ts `measuredText`.
fn measured_text(m: &Value) -> String {
    let q = &m["quality"];
    let f = |v: &Value| v.as_f64().unwrap_or(0.0);
    let pct = |x: f64| format!("{}%", round(x * 100.0));
    let quality = format!(
        "Quality: {} right where it answered, on {} of {} held-out cases.",
        pct(f(&q["right"]) / f(&q["accepted"])),
        pct(f(&q["accepted"]) / f(&q["n"])),
        q["n"]
    );
    let seconds = |v: &Value| {
        v.as_f64()
            .map_or("unbounded".into(), |ms| format!("{} s", round(ms / 1000.0)))
    };
    let paired = match m.get("paired") {
        Some(p) => format!(
            "Paired workflows: {} of {} tasks solved against {} of {} without, {} against {} per solved task ({}).",
            p["on"]["successes"],
            p["on"]["runs"],
            p["off"]["successes"],
            p["off"]["runs"],
            seconds(&p["on"]["msPerSuccess"]),
            seconds(&p["off"]["msPerSuccess"]),
            if p["pass"] == true {
                "passed"
            } else {
                "failed"
            }
        ),
        None => "Paired workflows: not measured.".into(),
    };
    format!("{quality} {paired}")
}

/// The profile's model and its experimental opt-in (configIfAny, else none and the default).
pub fn model_of(call: &Call) -> Option<(String, bool)> {
    let file = crate::profile::context::path_of(call, "config");
    // configIfAny: a config that does not read is none.
    let config = crate::profile::config::load(std::path::Path::new(&file)).flatten();
    let d = config.as_ref().map(|c| &c["decisions"]);
    Some((
        d.and_then(|d| d["model"].as_str())
            .unwrap_or("none")
            .to_owned(),
        d.and_then(|d| d["experimental"].as_bool()).unwrap_or(true),
    ))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let given = call.values.value("session");
    let session = match crate::decisions::scope::bound(call, given) {
        Ok(s) => s,
        Err(failure) => return Some(failure.answer(json)),
    };
    // A bound session's record has its id.
    let id = session["id"].as_str().unwrap_or_default();
    let (model, opted) = model_of(call).unwrap_or(("none".into(), true));
    let dir = crate::profile::context::path_of(call, "decisions");
    let state = match crate::decisions::session_decisions::read(&dir, id) {
        Some(Ok(s)) => s,
        Some(Err(message)) => return Some(fail(json, "invalid_config", &message)),
        // A file there that does not read: readFileSync's error.
        None => {
            let file = Path::new(&dir).join(format!("{id}.json"));
            let failure = crate::shared::state::read_text(&file)
                .err()
                .unwrap_or_else(|| {
                    Failure::new(
                        "invalid_config",
                        format!("{}: not valid JSON", file.display()),
                    )
                });
            return Some(failure.answer(json));
        }
    };
    let off = state.get("off") == Some(&Value::Bool(true));
    let sites: Vec<Value> = REQUEST_SITES
        .iter()
        .map(|site| {
            let (mode, experimental) = if off {
                ("off", false)
            } else {
                site_mode(&model, site, opted)
            };
            let mut s = json!({"site": site, "mode": mode});
            if model != "none" {
                s["acceptAt"] = number(accept_at(&model, site));
            }
            if experimental {
                s["experimental"] = json!(true);
            }
            if model != "none" {
                s["measured"] = measure(&model, site);
            }
            s
        })
        .collect();
    let project = match session["project"].as_str() {
        Some(p) if p != crate::sessions::record::store::GENERAL_PROJECT => p,
        _ => "General",
    };
    let uses: Vec<Value> = state["use"]
        .as_array()
        .into_iter()
        .flatten()
        .rev()
        .map(crate::decisions::session_decisions::use_data)
        .collect();
    // Jev's old provider-keyed answers cannot satisfy a request for the current pin.
    let ready = state["ready"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| {
            model != "jev"
                || r["evaluation"]["model"] == crate::decisions::systemone::model_id(&model)
        })
        .count();
    let data = json!({
        "session": id, "project": project, "model": model, "off": off, "sites": sites,
        "deadlines": {"automatic": 3000, "on-demand": 10000}, "packetChars": 4096,
        "ready": ready, "use": uses,
    });
    let rows: Vec<Vec<String>> = sites
        .iter()
        .map(|s| {
            let mode = s["mode"].as_str().unwrap_or_default();
            let mode = if mode == "on-demand" {
                "on demand"
            } else {
                mode
            };
            let ex = if s.get("experimental").is_some() {
                " (experimental)"
            } else {
                ""
            };
            let at = s
                .get("acceptAt")
                .map_or(String::new(), |a| format!("accepts at margin {a}"));
            vec![
                s["site"].as_str().unwrap_or_default().to_owned(),
                format!("{mode}{ex}"),
                at,
            ]
        })
        .collect();
    let refs = |rows: &[Vec<String>]| -> Vec<String> {
        let r: Vec<Vec<&str>> = rows
            .iter()
            .map(|r| r.iter().map(String::as_str).collect())
            .collect();
        crate::cli::columns::columns(&r)
    };
    let mut lines = vec![format!(
        "session {id} ({project}), model {model}{}",
        if off { ", off for this session" } else { "" }
    )];
    lines.extend(refs(&rows));
    for s in &sites {
        if let Some(m) = s.get("measured") {
            lines.push(format!(
                "{}: {}",
                s["site"].as_str().unwrap_or_default(),
                measured_text(m)
            ));
        }
    }
    lines.push(format!(
        "deadlines 3 s per turn, 10 s on demand; {ready} ready answers"
    ));
    if uses.is_empty() {
        lines.push("no decision use yet".into());
    } else {
        let rows: Vec<Vec<String>> = uses
            .iter()
            .map(|u| {
                let t = |k: &str| u[k].as_str().unwrap_or_default().to_owned();
                let took = if u.get("cached").is_some() {
                    "ready answer".to_owned()
                } else {
                    format!(
                        "{} ms",
                        crate::shared::formats::js_json::number_text(
                            u["latencyMs"].as_f64().unwrap_or(0.0)
                        )
                    )
                };
                vec![t("at"), t("site"), t("status"), took, t("reason")]
            })
            .collect();
        lines.extend(refs(&rows));
    }
    Some(say_data(json, &data, &lines.join("\n")))
}
