//! Faro's placing of one session on the board (core's sessions/signals/state.ts): `classify` by
//! ADR-0003's order, the attention weights, and the Decision the rules backend gives
//! (decisions/decide.ts, decisions/rules.ts `toAnswer`), its numbers worked in the same order so
//! they are the same doubles.

use serde_json::{Map, Value, json};

use crate::hook_signals::{Event, hook_state};
pub use crate::records::utc_ms as ms;

pub const AGENT_STATES: [&str; 6] = [
    "working",
    "waiting-permission",
    "waiting-question",
    "idle",
    "done",
    "failed",
];
const LEVELS: [&str; 5] = ["none", "low", "medium", "high", "urgent"];
const FRESH_MS: f64 = 60_000.0;
const HOOK: f64 = 0.95;
const STALE_HOOK: f64 = 0.8;
const PROCESS: f64 = 0.85;
const TAIL: f64 = 0.6;

pub fn waiting(state: &str) -> bool {
    state == "waiting-permission" || state == "waiting-question"
}
pub fn final_state(state: &str) -> bool {
    matches!(state, "done" | "failed" | "stopped")
}

/// A pane as the signals see it.
pub struct Window {
    pub exists: bool,
    pub dead: bool,
    pub dead_status: Option<i64>,
    pub dead_signal: Option<String>,
}

/// `SessionSignals`, less a listing and a model's placement, which this port does not read.
pub struct Signals<'a> {
    pub now_ms: i64,
    pub now: String,
    pub agent: &'a str,
    pub background: bool,
    pub last: &'a Value,
    pub ended: bool,
    pub event: Option<&'a Event>,
    pub window: Window,
    pub tail: Option<&'a str>,
    pub priority: f64,
}

/// `classify`: where the session is now, as a lastState.
pub fn classify(s: &Signals) -> Option<Value> {
    let last = s.last;
    let seen = |state: &str, confidence: f64, source: &str| {
        let at = if last["state"] == state {
            last["at"].clone()
        } else {
            json!(s.now)
        };
        json!({"state": state, "confidence": confidence, "source": source, "at": at})
    };
    if s.ended {
        return Some(last.clone());
    }
    let from_hook = match s.event {
        Some(e) => hook_state(s.agent, e)?,
        None => None,
    };
    if !s.window.exists || s.window.dead {
        if s.background || final_state(last["state"].as_str()?) {
            return Some(last.clone());
        }
        if let (Some(e), Some(state @ ("done" | "failed"))) = (s.event, from_hook) {
            return Some(
                json!({"state": state, "confidence": HOOK, "source": "hook", "at": e["at"]}),
            );
        }
        let state = if s.window.dead {
            if s.window.dead_signal.is_some() || s.window.dead_status.unwrap_or(0) != 0 {
                "failed"
            } else {
                "done"
            }
        } else {
            "done"
        };
        return Some(seen(state, PROCESS, "tmux"));
    }
    if let (Some(state), Some(e)) = (from_hook, s.event) {
        let age = (s.now_ms - ms(e["at"].as_str()?)?) as f64;
        // With no listing, the hook speaks at its own confidence.
        let confidence = if age < FRESH_MS { HOOK } else { STALE_HOOK };
        return Some(
            json!({"state": state, "confidence": confidence, "source": "hook", "at": e["at"]}),
        );
    }
    let from_tail = s.tail.and_then(|t| crate::screen::state(s.agent, t));
    if let Some(state) = from_tail {
        return Some(seen(state, TAIL, "tmux"));
    }
    Some(last.clone())
}

/// `attentionWeights`, as (level, weight) pairs.
fn attention_weights(c: &Value, s: &Signals) -> Option<Vec<(&'static str, f64)>> {
    if s.ended {
        return Some(vec![("none", 1.0)]);
    }
    let seconds = f64::max(0.0, (s.now_ms - ms(c["at"].as_str()?)?) as f64 / 1000.0);
    let p = s.priority.clamp(0.0, 1.0);
    let grow = |span: f64| f64::min(1.0, seconds / span);
    Some(match c["state"].as_str()? {
        "waiting-permission" | "waiting-question" => {
            vec![("high", 1.0), ("urgent", 3.0 * grow(300.0) + p)]
        }
        "failed" => vec![("medium", 1.0), ("high", grow(600.0) + p)],
        "idle" => vec![("low", 1.0), ("medium", grow(600.0) + p)],
        "done" => vec![("low", 1.0)],
        _ => vec![("none", 1.0), ("low", p)],
    })
}

/// `weight`: a usable weight, else 0.
fn weight(weights: &[(&str, f64)], name: &str) -> f64 {
    // A later key of a JS object literal wins; these name each level once.
    let value = weights
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(0.0, |(_, w)| *w);
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

/// `toAnswer` of a Choice or a Score: its answer, probabilities and confidence.
fn to_answer(id: &str, kind: &str, names: &[&str], weights: &[(&str, f64)]) -> (Value, f64) {
    let top = names
        .iter()
        .map(|n| weight(weights, n))
        .fold(f64::NEG_INFINITY, f64::max);
    let raw: Vec<f64> = names
        .iter()
        .map(|n| {
            if top > 0.0 {
                weight(weights, n) / top
            } else {
                1.0
            }
        })
        .collect();
    let total = raw.iter().fold(0.0, |a, b| a + b);
    let ps: Vec<f64> = raw.iter().map(|w| w / total).collect();
    let mut probabilities = Map::new();
    for (n, p) in names.iter().zip(&ps) {
        probabilities.insert((*n).into(), json!(p));
    }
    let confidence = ps.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let answer = if kind == "Choice" {
        let at = ps.iter().position(|p| *p == confidence).unwrap_or(0);
        json!(names[at])
    } else {
        let last = (names.len() - 1) as f64;
        json!(
            ps.iter()
                .enumerate()
                .fold(0.0, |sum, (i, p)| sum + (p * i as f64) / last)
        )
    };
    let score = answer.as_f64().unwrap_or(0.0);
    (
        json!({"id": id, "kind": kind, "answer": answer, "probabilities": probabilities, "confidence": confidence}),
        score,
    )
}

/// `classifySession`: the lastState, the attention, and the rules' Decision at `at`.
pub fn place(s: &Signals, at: &str) -> Option<(Value, f64, Value)> {
    let c = classify(s)?;
    let confidence = c["confidence"].as_f64()?;
    let rest = (1.0 - confidence) / (AGENT_STATES.len() - 1) as f64;
    let state: Vec<(&str, f64)> = AGENT_STATES
        .iter()
        .map(|n| (*n, if c["state"] == *n { confidence } else { rest }))
        .collect();
    let human = AGENT_STATES
        .iter()
        .filter(|n| waiting(n))
        .fold(0.0, |sum, n| {
            sum + state.iter().find(|(k, _)| k == n).map_or(0.0, |(_, w)| *w)
        });
    let attention = attention_weights(&c, s)?;
    let (choice, _) = to_answer("state", "Choice", &AGENT_STATES, &state);
    let (score, _) = to_answer("attention", "Score", &LEVELS, &attention);
    let probability = human.clamp(0.0, 1.0);
    let noul = json!({"id": "human", "kind": "Noul", "answer": probability > 0.5, "probabilities": probability});
    let (_, answer) = to_answer("attention", "Score", &LEVELS, &attention);
    let decision = json!({
        "questions": [
            {"kind": "Choice", "id": "state", "options": AGENT_STATES},
            {"kind": "Score", "id": "attention", "levels": LEVELS},
            {"kind": "Noul", "id": "human", "statement": "A human is needed now"},
        ],
        "answers": [choice, score, noul],
        "backend": "rules",
        "at": at,
        "latencyMs": 0,
    });
    Some((c, answer, decision))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_a_fresh_stop_as_idle_low() {
        let last = json!({"state": "working", "confidence": 0.95, "at": "2026-01-01T00:00:00.000Z", "source": "hook"});
        let stop = json!({"at": "2026-01-01T00:00:00.000Z", "event": "Stop"});
        let s = Signals {
            now_ms: ms("2026-01-01T00:00:30.000Z").unwrap_or_default(),
            now: "2026-01-01T00:00:30.000Z".into(),
            agent: "claude",
            background: false,
            last: &last,
            ended: false,
            event: Some(&stop),
            window: Window {
                exists: true,
                dead: false,
                dead_status: None,
                dead_signal: None,
            },
            tail: None,
            priority: 0.5,
        };
        let (c, attention, decision) = place(&s, "2026-01-01T00:00:30.000Z").unwrap_or_default();
        assert_eq!(c["state"], "idle");
        assert_eq!(c["confidence"], 0.95);
        assert!(attention > 0.25 && attention < 0.5);
        assert_eq!(decision["answers"][0]["answer"], "idle");
    }
}
