//! What an agent printed or wrote, read: its pane, its prompt, its transcript and a headless run's result.

pub mod codex_command;
pub mod codex_rollout;
pub mod codex_turns;
pub mod first_page;
pub mod prompt_readers;
pub mod run_result;
pub mod screen;
pub(crate) mod tail;
pub mod turn_stats;
pub mod turns;
