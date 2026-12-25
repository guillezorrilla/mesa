//! The ways a pull request is merged: how a person names one, and how each provider does.

use crate::cli::dispatch::Call;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Method {
    Squash,
    Merge,
    Rebase,
    FastForward,
}

impl Method {
    pub(crate) const ALL: [Method; 4] = [
        Method::Squash,
        Method::Merge,
        Method::Rebase,
        Method::FastForward,
    ];

    /// Its flag, and its name in JSON and receipts.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Method::Squash => "squash",
            Method::Merge => "merge",
            Method::Rebase => "rebase",
            Method::FastForward => "fast-forward",
        }
    }

    /// Those Mesa can do on `provider`, whatever a repository there allows.
    pub(super) fn on(provider: &str) -> Vec<Method> {
        let bitbucket = provider == "bitbucket";
        let mut all = Vec::from(Method::ALL);
        all.retain(|m| match bitbucket {
            true => m.strategy().is_some(),
            false => *m != Method::FastForward,
        });
        all
    }

    /// The one whose flag was given; the CLI's checks let one through.
    pub(super) fn asked(call: &Call) -> Option<Method> {
        let mut all = Method::ALL.into_iter();
        all.find(|m| call.values.given(m.name()))
    }

    /// GitHub's PullRequestMergeMethod.
    pub(super) fn of_github(name: &str) -> Option<Method> {
        match name {
            "SQUASH" => Some(Method::Squash),
            "MERGE" => Some(Method::Merge),
            "REBASE" => Some(Method::Rebase),
            _ => None,
        }
    }

    /// Bitbucket's strategy, of those `twg bitbucket pull-requests merge` takes.
    pub(super) fn strategy(self) -> Option<&'static str> {
        match self {
            Method::Squash => Some("squash"),
            Method::Merge => Some("merge_commit"),
            Method::FastForward => Some("fast_forward"),
            Method::Rebase => None,
        }
    }

    pub(super) fn of_strategy(name: &str) -> Option<Method> {
        let mut all = Method::ALL.into_iter();
        all.find(|m| m.strategy() == Some(name))
    }
}

/// A Bitbucket strategy `twg` cannot do, as Bitbucket's own page writes it.
pub(super) fn in_words(strategy: &str) -> String {
    match strategy {
        "squash_fast_forward" => "squash, fast forward".into(),
        "rebase_fast_forward" => "rebase, fast forward".into(),
        "rebase_merge" => "rebase, merge".into(),
        other => other.replace('_', " "),
    }
}
