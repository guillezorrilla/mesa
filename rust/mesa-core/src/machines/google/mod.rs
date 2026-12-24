//! A machine that Mesa makes at Google and deletes again (ADR-0058), over Google's own `gcloud` with a sign-in
//! of Mesa's own. Nothing is made before the person's yes, what is made is written down first (made.rs), and
//! only what bears its mark is ever deleted.

mod begin;
mod create;
mod delete;
mod gcloud;
mod look;
mod lost;
pub(super) mod made;
mod network;
mod places;
mod projects;
mod reach;
mod refused;
mod stand;
mod vm;

pub(super) use self::create::answer as create;
pub(super) use self::delete::{answer as delete, sign_out};
pub(super) use self::reach::gateway;
pub(super) use self::stand::{instances_page, link_json};
