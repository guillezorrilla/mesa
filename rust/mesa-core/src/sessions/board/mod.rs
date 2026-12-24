//! The board: session rows, Faro's placing and what each session's agent says now.

pub mod antigravity;
pub mod claude;
pub mod codex;
pub mod crew;
pub mod crew_news;
pub mod faro;
pub mod line_counts;
pub mod list;
pub mod look;
pub mod pull_requests;
pub mod readings;
pub mod successors;
pub mod table;
pub mod tree;

/// What session `r`'s own agent record says in place of the state hook event `e` gave: Codex's
/// rollout and pane, Antigravity's pane, or a Claude turn interrupted since.
pub fn moved_on(
    r: &serde_json::Value,
    e: &crate::hooks::signals::Event,
    now_ms: i64,
    tail: Option<&str>,
) -> Option<codex::Reading> {
    codex::moved_on(r, e, now_ms, tail)
        .or_else(|| antigravity::moved_on(r, e, now_ms, tail))
        .or_else(|| claude::interrupted(r, e))
}
