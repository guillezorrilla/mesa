//! How the company's sink does: `mesa audit status`, and what `mesa doctor` warns of.

use serde_json::{Value, json};

use crate::audit::chain::{Chain, State};
use crate::audit::moved;
use crate::audit::records::{self, Scope};
use crate::audit::sink::{self, Sink};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::managed::Managed;

const DAY: i64 = 24 * 60 * 60 * 1000;

/// `mesa audit status`: the sink, when it last got something, and what waits.
pub fn status(call: &Call, config: &Value) -> Result<Value, Failure> {
    let mut data = json!({"sink": null, "managed": false, "lastSent": null, "pending": 0,
        "lastError": null, "held": 0, "person": crate::audit::who::now().person});
    match moved::read(call) {
        Ok(moved) => data["held"] = json!(moved.count()),
        // Then nothing is sent.
        Err(broken) => data["lastError"] = json!(broken.message),
    }
    let sink = match sink::of(call) {
        Ok(Some(sink)) => sink,
        Ok(None) => return Ok(data),
        // While the file is broken nobody knows where; nothing is sent.
        Err(broken) => {
            data["managed"] = json!(true);
            data["lastError"] = json!(broken.message);
            return Ok(data);
        }
    };
    data["sink"] = sink.seen();
    data["managed"] = json!(true);
    data["profiles"] = json!(sink.profiles);
    data["sends"] = json!(sink.ours);
    data["profileHere"] = json!(sink.has_profile(call));
    if !sink.ours {
        return Ok(data);
    }
    let waiting = Waiting::of(call, config, &sink);
    data["lastSent"] = json!(waiting.state.last_sent);
    if data["lastError"].is_null() {
        data["lastError"] = json!(waiting.state.last_error);
    }
    data["pending"] = json!(waiting.pending);
    data["scheduler"] = json!(crate::automations::scheduler::installed(call)?);
    Ok(data)
}

/// How many records of this profile its company's sink has yet to get; none without one.
pub(crate) fn unsent(call: &Call, config: &Value) -> Result<usize, Failure> {
    let sink = sink::of(call)?.filter(|sink| sink.ours);
    Ok(sink.map_or(0, |sink| Waiting::of(call, config, &sink).pending))
}

/// What has not been sent.
struct Waiting {
    state: State,
    pending: usize,
    /// When the oldest of it happened.
    oldest: Option<i64>,
}

impl Waiting {
    fn of(call: &Call, config: &Value, sink: &Sink) -> Waiting {
        let dir = sink::dir(call);
        let known = Chain::written(&dir);
        let scope = Scope {
            projects: sink.projects.clone(),
            known: &known,
            fresh: false,
        };
        let entries = records::entries(call, config, &scope);
        Waiting {
            state: Chain::peek(&dir).unwrap_or_default(),
            pending: entries.len(),
            oldest: entries
                .first()
                .and_then(|e| crate::shared::schema::iso_ms(&e.at)),
        }
    }
}

/// What `mesa doctor` warns of: no profile here is one it is for, no scheduler, or records that have
/// waited more than a day.
pub fn warnings(call: &Call, managed: &Managed) -> Vec<String> {
    let Some(sink) = sink::read(call, managed) else {
        return Vec::new();
    };
    if !sink.has_profile(call) {
        let names = sink.profiles.join(", ");
        return vec![format!(
            "the audit sink is for the profile {names}, and this Mac has none"
        )];
    }
    if !sink.ours {
        return Vec::new();
    }
    let mut said = Vec::new();
    if crate::automations::scheduler::installed(call).is_ok_and(|on| !on) {
        said.push(
            "audit.sink: nothing is sent until the scheduler is on: mesa automations install"
                .to_owned(),
        );
    }
    let Ok(config) = crate::profile::config::opened(call) else {
        return said;
    };
    let waiting = Waiting::of(call, &config, &sink);
    let sent = waiting
        .state
        .last_sent
        .as_deref()
        .and_then(crate::shared::schema::iso_ms);
    let since = waiting.oldest.max(sent);
    if since.is_some_and(|at| crate::shared::state::now_ms() - at > DAY) && waiting.pending > 0 {
        let why = waiting
            .state
            .last_error
            .map(|why| format!(": {why}"))
            .unwrap_or_default();
        said.push(format!(
            "audit.sink: {} records have waited more than a day{why}",
            waiting.pending
        ));
    }
    said
}
