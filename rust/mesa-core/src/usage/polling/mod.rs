//! Plan limits asked of each agent's provider or of the agent itself (ADR-0038). Claude Code's poll is
//! usage/claude_poll.rs, a path ci.yml names.

pub mod antigravity_limits;
pub mod antigravity_poll;
pub mod claude_refresh;
pub mod codex_account;
pub mod provider_poll;

use crate::cli::dispatch::Call;

/// `agent` signed in: what was read before goes, the "not signed in" that waits for a refresh too,
/// so the next poll asks. The old figures may be another account's.
pub fn signed_in(call: &Call, agent: &str) {
    provider_poll::forget(&provider_poll::file(call), agent);
    provider_poll::forget(&crate::usage::limits::plan_limits::file(call), agent);
}
