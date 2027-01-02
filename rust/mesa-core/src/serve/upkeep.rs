//! Background upkeep at app startup and while the command server runs.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::serve::call::Input;

/// How long after the start, which has work enough, and then how often.
const FIRST: Duration = Duration::from_secs(60);
const EVERY: Duration = Duration::from_secs(15 * 60);
/// How long a refresh may take.
const LIMIT: Duration = Duration::from_secs(10 * 60);

/// In a thread of its own, for as long as this process serves.
pub(crate) fn start(call: &Call) {
    let call = call.clone();
    std::thread::spawn(move || {
        // A Slack listener outlives an app update. Refresh it before the first scheduled upkeep,
        // without waiting for the person to open Connectors or asking the Keychain for tokens.
        if let Some(agent) = crate::shared::launch_agent::Agent::slack(&call)
            && agent.exists()
            && !crate::profile::managed::rules::off("slack.enabled")
            && crate::slack::settings::connected(&call).is_ok()
        {
            agent.update(crate::shared::self_path::me().as_deref());
        }
        std::thread::sleep(FIRST);
        loop {
            for dir in folders(&call) {
                crate::shared::temp_files::clear(&dir);
            }
            refresh(&call);
            std::thread::sleep(EVERY);
        }
    });
}

/// Where Mesa keeps its state files: the profile's folder, its sessions' and its usage ledger's, and the
/// profiles' own.
fn folders(call: &Call) -> Vec<PathBuf> {
    let root = PathBuf::from(crate::profile::context::path_of(call, "root"));
    let sessions = PathBuf::from(crate::profile::context::path_of(call, "sessions"));
    let usage = PathBuf::from(crate::profile::context::path_of(call, "usage"));
    let usage = crate::usage::files::folder(&usage);
    let all = root.parent().map(Path::to_owned);
    [Some(root), Some(sessions), Some(usage), all]
        .into_iter()
        .flatten()
        .collect()
}

/// In a process of its own, whose memory goes with it. Without a bot nothing shows the rows as they
/// are: what else reads the ledger refreshes it.
fn refresh(call: &Call) {
    let bots = crate::bots::store::list(call).unwrap_or_default();
    let Some(name) = bots.first().and_then(|bot| bot["name"].as_str()) else {
        return;
    };
    let args = json!(["--json", "bots", "usage", "--days=1", "--", name]);
    let args: Vec<String> = serde_json::from_value(args).unwrap_or_default();
    let _ = crate::serve::call::run(
        &args,
        None,
        None,
        Input::Given(String::new()),
        Some(LIMIT),
        |_| {},
    );
}
