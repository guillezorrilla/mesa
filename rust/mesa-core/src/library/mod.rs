//! The Company library: the Skills a company shares in a private git repository it owns, received by a
//! joined profile and used only when a version passes every check (docs/spikes/org-repo.md).

pub(crate) mod check;
pub(crate) mod command;
pub(crate) mod compare;
pub(crate) mod content;
pub(crate) mod desk;
pub(crate) mod draft;
pub(crate) mod draft_command;
pub(crate) mod folder;
pub(crate) mod host;
pub(crate) mod host_people;
pub(crate) mod host_rules;
pub(crate) mod invitation;
pub(crate) mod join;
pub(crate) mod key_command;
pub(crate) mod ledger;
pub(crate) mod mark;
pub(crate) mod news;
pub(crate) mod own_key;
pub(crate) mod people;
pub(crate) mod place;
pub(crate) mod proposal;
pub(crate) mod propose;
pub(crate) mod repo;
pub(crate) mod repo_host;
pub(crate) mod repo_write;
pub(crate) mod role_change;
pub(crate) mod role_marks;
pub(crate) mod roles;
pub(crate) mod signature;
pub(crate) mod staff;
pub(crate) mod staff_list;
pub(crate) mod start;
pub(crate) mod take;
