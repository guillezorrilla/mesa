//! The agents whose Plan limits Mesa reads, in Mesa's order, and what it calls each.

struct Agent {
    id: &'static str,
    name: &'static str,
    /// What a notice calls it.
    short: &'static str,
}

const AGENTS: [Agent; 3] = [
    Agent {
        id: "claude",
        name: "Claude Code",
        short: "Claude",
    },
    Agent {
        id: "codex",
        name: "Codex",
        short: "Codex",
    },
    Agent {
        id: "antigravity",
        name: "Antigravity",
        short: "Antigravity",
    },
];

fn find(id: &str) -> Option<&'static Agent> {
    AGENTS.iter().find(|agent| agent.id == id)
}

/// The ids of those installed: their program is on PATH.
pub fn installed() -> Vec<&'static str> {
    AGENTS
        .iter()
        .map(|agent| agent.id)
        .filter(|id| {
            crate::agents::command::binary(id)
                .is_some_and(|(program, _)| crate::shared::programs::which::on_path(program))
        })
        .collect()
}

/// An agent's name: `Claude Code`.
pub fn name(id: &str) -> &str {
    find(id).map_or(id, |agent| agent.name)
}

/// What a notice calls an agent: `Claude`.
pub fn short_name(id: &str) -> &str {
    find(id).map_or(id, |agent| agent.short)
}
