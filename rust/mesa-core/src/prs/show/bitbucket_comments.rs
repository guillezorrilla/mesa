//! The comments of a Bitbucket pull request: which others see, which are my drafts, and their threads.

use serde_json::Value;

use crate::prs::reach::fields::user;

/// The comments others see: not deleted, and not someone's pending draft.
pub(crate) fn posted(all: &[Value]) -> Vec<&Value> {
    all.iter()
        .filter(|c| c["deleted"] != true && c["pending"] != true)
        .collect()
}

/// My Pending drafts among `all`.
pub(crate) fn my_drafts<'a>(all: &'a [Value], me: &str) -> impl Iterator<Item = &'a Value> {
    all.iter().filter(move |c| {
        c["pending"] == true && c["deleted"] != true && user(&c["user"]).as_deref() == Some(me)
    })
}

/// The comment at the top of the Bitbucket thread that holds comment `id` of `all`.
pub(crate) fn root_of(all: &[Value], id: &Value) -> Value {
    let parent_of = |id: &Value| {
        all.iter()
            .find(|c| c["id"] == *id)
            .map(|c| c["parent"]["id"].clone())
    };
    let mut at = id.clone();
    let mut hops = 0;
    while let Some(up) = parent_of(&at).filter(|u| !u.is_null()) {
        if hops >= 100 {
            break;
        }
        at = up;
        hops += 1;
    }
    at
}
