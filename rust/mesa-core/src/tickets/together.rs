//! Reading several trackers at the same time, each on its own connection and within a limit, so
//! that one that fails or hangs costs the others nothing.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sources::fetch::Sources;
use crate::tickets::service::{UNREAD, finished, source_of};
use crate::tickets::views;

/// How long one tracker may take before the answer goes on without it.
const LIMIT: Duration = Duration::from_secs(30);

/// Every tracker, or `only` the one.
pub(super) fn chosen(only: Option<&str>) -> Vec<&'static str> {
    let all = views::PROVIDERS.iter().map(|(id, _)| *id);
    all.filter(|id| only.is_none_or(|only| only == *id))
        .collect()
}

/// Trackers being read.
pub(super) struct Reads<T> {
    trackers: Vec<&'static str>,
    heard: mpsc::Receiver<(usize, T)>,
    until: Instant,
}

impl<T: Send + 'static> Reads<T> {
    /// `read` begun for each tracker of `asks` with what it is asked for.
    pub(super) fn start<A: Send + 'static>(
        call: &Call,
        asks: Vec<(&'static str, A)>,
        read: fn(&Sources, &A) -> T,
    ) -> Reads<T> {
        let trackers = asks.iter().map(|(tracker, _)| *tracker).collect();
        let jobs = asks.into_iter().map(|(_, ask)| {
            let src =
                Sources::of(call).expect("INFALLIBLE: Sources::of always gives the profile's");
            move || read(&src, &ask)
        });
        Reads {
            trackers,
            until: Instant::now() + LIMIT,
            heard: started(jobs.collect()),
        }
    }

    /// Each tracker with what it answered, or why it did not.
    pub(super) fn finish(self) -> Vec<(&'static str, Result<T, String>)> {
        let answers = answered(&self.heard, self.trackers.len(), self.until);
        self.trackers.into_iter().zip(answers).collect()
    }
}

/// `jobs` run at the same time, each result by its job's place.
pub(super) fn started<T: Send + 'static>(
    jobs: Vec<impl FnOnce() -> T + Send + 'static>,
) -> mpsc::Receiver<(usize, T)> {
    let (say, heard) = mpsc::channel();
    for (at, job) in jobs.into_iter().enumerate() {
        let say = say.clone();
        // Not scoped: a job past its time is left behind, not waited for.
        std::thread::spawn(move || say.send((at, job())));
    }
    heard
}

/// What the `count` jobs of `heard` answered by `until`; for one that did not, why.
pub(super) fn answered<T>(
    heard: &mpsc::Receiver<(usize, T)>,
    count: usize,
    until: Instant,
) -> Vec<Result<T, String>> {
    let mut all: Vec<Option<T>> = (0..count).map(|_| None).collect();
    let why = loop {
        match heard.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok((at, answer)) => all[at] = Some(answer),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                break format!("it did not answer within {} seconds", LIMIT.as_secs());
            }
            // Every job ended: one with no answer panicked.
            Err(mpsc::RecvTimeoutError::Disconnected) => break UNREAD.to_owned(),
        }
    };
    all.into_iter()
        .map(|answer| answer.ok_or_else(|| why.clone()))
        .collect()
}

/// `entry` with why its tracker lists nothing, or not everything, after what it already says, and
/// the source to connect; `site` is the one that failed, of several.
pub(super) fn failed(entry: &mut Value, failure: &Failure, site: Option<&Value>) {
    let name = site.and_then(|site| site["name"].as_str());
    let why = match name {
        Some(name) => format!("{name}: {}", failure.message),
        None => failure.message.clone(),
    };
    entry["error"] = match entry["error"].as_str() {
        Some(said) => json!(format!("{said}; {why}")),
        None => json!(why),
    };
    if let Some(source) = failure.details.as_ref().and_then(|d| d.get("connect")) {
        entry["connect"] = source.clone();
    }
}

/// The places `tracker`'s connection reaches, or why it reaches none.
pub(super) fn places(src: &Sources, tracker: &str) -> Result<Vec<Value>, Failure> {
    finished(src.reached(source_of(tracker)))
}

/// Whether `tracker` keeps its scopes in places of its own, an Atlassian site or a ClickUp
/// Workspace; a scope of the others is told by its id alone.
pub(super) fn has_places(tracker: &str) -> bool {
    ["jira", "clickup"].contains(&tracker)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_past_its_time_or_broken_leaves_the_others_their_answer() {
        let job = |n: u64| {
            move || {
                std::thread::sleep(Duration::from_secs(n * 60));
                n
            }
        };
        let soon = Instant::now() + Duration::from_millis(300);
        let all = answered(&started(vec![job(0), job(1)]), 2, soon);
        assert_eq!(all[0], Ok(0));
        assert!(
            all[1]
                .as_ref()
                .is_err_and(|why| why.contains("did not answer"))
        );

        let broken = |fails: bool| move || assert!(!fails);
        let all = answered(
            &started(vec![broken(true), broken(false)]),
            2,
            Instant::now() + LIMIT,
        );
        assert_eq!(all, [Err(UNREAD.to_owned()), Ok(())]);
    }
}
