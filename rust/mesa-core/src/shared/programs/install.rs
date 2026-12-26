//! How a person installs each program Mesa runs, on this system.

use crate::shared::system::{self, System};

/// The command, or the address of the page that says how, for one no package has.
pub fn how(program: &str) -> &'static str {
    on(system::here(), program)
}

/// The same on `system`, for a program of another computer.
pub fn on(system: System, program: &str) -> &'static str {
    match (system, program) {
        (System::Mac, "tmux") => "brew install tmux",
        (System::Mac, "claude") => "brew install --cask claude-code",
        (System::Mac, "codex") => "brew install --cask codex",
        (System::Mac, "agy") => "https://antigravity.google/docs/cli/install/",
        (System::Mac, "gh") => "brew install gh",
        (System::Mac, "obsidian") => "brew install --cask obsidian",
        (System::Mac, "twg") => "brew install atlassian/twg/twg",
        (System::Linux, "claude") => "curl -fsSL https://claude.ai/install.sh | bash",
        (System::Linux, "codex") => "curl -fsSL https://chatgpt.com/codex/install.sh | sh",
        (System::Linux, "agy") => "curl -fsSL https://antigravity.google/cli/install.sh | bash",
        (System::Linux, "twg") => {
            "https://developer.atlassian.com/platform/teamwork-graph/twg-cli/getting-started/installation/"
        }
        // Debian's and Ubuntu's names; another Linux has the same programs under its own.
        (System::Linux, "tmux") => "sudo apt-get install -y tmux",
        (System::Linux, "gh") => "sudo apt-get install -y gh",
        (System::Linux, "git") => "sudo apt-get install -y git",
        _ => "from its own site",
    }
}

/// What a command that needs tmux says without it.
pub fn no_tmux() -> String {
    format!("tmux not found on PATH; install with `{}`", how("tmux"))
}
