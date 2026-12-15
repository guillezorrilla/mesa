//! The agents whose Plan limits Mesa reads, in Mesa's order, and what it calls each.

/// Each agent's id, its name, and the shorter one a notice uses.
const AGENTS: [(&str, &str, &str); 3] = [
    ("claude", "Claude Code", "Claude"),
    ("codex", "Codex", "Codex"),
    ("antigravity", "Antigravity", "Antigravity"),
];

/// The ids of those installed: their program is on PATH.
pub fn installed() -> Vec<&'static str> {
    AGENTS
        .iter()
        .map(|agent| agent.0)
        .filter(|id| {
            crate::agents::command::binary(id)
                .is_some_and(|(program, _)| crate::shared::which::on_path(program))
        })
        .collect()
}

/// `agent`'s name: `Claude Code`.
pub fn name(agent: &str) -> &str {
    AGENTS.iter().find(|a| a.0 == agent).map_or(agent, |a| a.1)
}

/// What a notice calls `agent`: `Claude`.
pub fn short_name(agent: &str) -> &str {
    AGENTS.iter().find(|a| a.0 == agent).map_or(agent, |a| a.2)
}
