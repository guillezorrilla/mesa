//! The approval preset and Plan mode a hosted Codex was last given. Its app-server is told both with a
//! turn and starts without them, so its host tells them to each new process: from the session's journal,
//! or, for a new session, from that of the one it goes on from.

use std::path::Path;

use serde_json::{Map, Value};

use crate::agents::permission_modes::CODEX_PRESETS;
use crate::agents::runner::Runner;
use crate::cli::dispatch::Call;
use crate::sessions::host::session::{journal_file, journal_lines, read_journal};

#[derive(Default)]
pub(super) struct Modes {
    preset: Option<String>,
    /// Whether it plans; none when it never did.
    plans: Option<bool>,
}

impl Modes {
    /// What the journal of `record`'s session says, or that of the session it goes on from when it has
    /// none yet. A bot's or a share's preset is its permissionMode.
    pub fn of(call: &Call, record: &Map<String, Value>) -> (Modes, bool) {
        let text = |r: &Map<String, Value>, key: &str| r.get(key)?.as_str().map(str::to_owned);
        let journal = |id: &str| read_journal(&journal_file(call, id)).unwrap_or_default();
        let own = journal(&text(record, "id").unwrap_or_default());
        let mut carried = false;
        let mut said = own;
        if said.is_empty() {
            let from = ["resumedFrom", "handoffFrom"]
                .iter()
                .find_map(|key| text(record, key))
                .or_else(|| text(record, "forkOf").and_then(|_| text(record, "parent")));
            let dir = crate::profile::context::path_of(call, "sessions");
            let from = from
                .and_then(|id| crate::sessions::record::store::get(Path::new(&dir), &id))
                .filter(|r| {
                    text(r, "agent").as_deref() == Some("codex")
                        && text(r, "view").as_deref() == Some("structured")
                });
            if let Some(id) = from.and_then(|r| text(&r, "id")) {
                said = journal(&id);
                carried = true;
            }
        }
        let mut modes = Modes::read(&said);
        // A switch or wake can have a newer preset than the journal. Never grant full
        // access to a fork or handoff just because the source chose it.
        if let Some(mode) = text(record, "agentMode") {
            modes.preset = CODEX_PRESETS.iter().any(|p| p.0 == mode).then_some(mode);
        }
        if record.contains_key("permissionMode")
            || modes.preset.as_deref().is_some_and(|mode| {
                (mode == "full-access" && carried && !record.contains_key("resumedFrom"))
                    || crate::profile::managed::agents::mode("codex", mode).is_err()
            })
        {
            modes.preset = None;
        }
        (
            modes,
            carried || !super::mode_kept::started_at(record).is_empty(),
        )
    }

    fn read(journal: &str) -> Modes {
        let mut modes = Modes::default();
        for line in journal_lines(journal) {
            let entry = crate::shared::formats::js_json::parse_lossy(line).unwrap_or_default();
            let sent = &entry["sent"];
            let Some(mode) = sent["mode"].as_str().filter(|_| sent["type"] == "mode") else {
                continue;
            };
            if mode == "plan" {
                modes.plans = Some(true);
                continue;
            }
            modes.plans = modes.plans.map(|_| false);
            let keeps = CODEX_PRESETS.iter().any(|p| p.0 == mode);
            modes.preset = keeps.then(|| mode.to_owned());
        }
        modes
    }

    /// The modes that, given in this order, come to these: the new session's journal starts with them.
    pub fn given(&self) -> Vec<&str> {
        let preset = self.preset.as_deref();
        match self.plans {
            Some(true) => preset.into_iter().chain(["plan"]).collect(),
            // Its thread may still plan until it is told otherwise.
            Some(false) => preset.map_or(Vec::new(), |preset| vec!["plan", preset]),
            None => preset.into_iter().collect(),
        }
    }

    /// Has `runner` start its next turn in them.
    pub fn give(&self, runner: &Runner) {
        if let Some(preset) = &self.preset {
            runner.set_permission_mode(preset);
        }
        if let Some(plans) = self.plans {
            runner.set_planning(plans);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Modes;

    #[test]
    fn its_modes_are_those_it_was_given_last() {
        let given = |modes: &[&str]| {
            let line = |m: &&str| format!(r#"{{"at":"t","sent":{{"type":"mode","mode":"{m}"}}}}"#);
            let journal: Vec<String> = modes.iter().map(line).collect();
            let modes = Modes::read(&journal.join("\n"));
            modes.given().join(" ")
        };
        assert_eq!(given(&["read-only", "auto", "plan"]), "auto plan");
        assert_eq!(given(&["plan", "auto", "read-only"]), "plan read-only");
        assert_eq!(given(&["auto", "full-access"]), "full-access");
        assert_eq!(given(&[]), "");
    }
}
