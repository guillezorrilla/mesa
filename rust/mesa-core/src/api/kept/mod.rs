//! What Mesa keeps encrypted for a profile's API work: an import's undo, a workspace's jar
//! and the secret values a person saved.
pub(super) mod jar;
pub(super) mod recovery;
pub(crate) mod sealed;
pub(super) mod secrets;
