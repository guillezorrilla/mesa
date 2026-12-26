//! What a review is finished as.

use crate::cli::output::Failure;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Verdict {
    Comment,
    Approve,
    Changes,
}

impl Verdict {
    pub(super) fn named(name: &str) -> Result<Self, Failure> {
        match name {
            "comment" => Ok(Self::Comment),
            "approve" => Ok(Self::Approve),
            "changes" => Ok(Self::Changes),
            _ => Err(Failure::usage("--as is comment, approve or changes")),
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Comment => "comment",
            Self::Approve => "approve",
            Self::Changes => "changes",
        }
    }

    /// GitHub's PullRequestReviewEvent.
    pub(super) fn event(self) -> &'static str {
        match self {
            Self::Comment => "COMMENT",
            Self::Approve => "APPROVE",
            Self::Changes => "REQUEST_CHANGES",
        }
    }

    /// twg's own call for it, and what that sends; a Bitbucket comment has none.
    pub(super) fn twg(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Comment => None,
            Self::Approve => Some(("approve", "The approval")),
            Self::Changes => Some(("request-changes", "The request for changes")),
        }
    }

    pub(super) fn done(self) -> &'static str {
        match self {
            Self::Comment => "Commented on",
            Self::Approve => "Approved",
            Self::Changes => "Requested changes on",
        }
    }
}
