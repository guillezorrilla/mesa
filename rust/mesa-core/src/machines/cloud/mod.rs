//! A machine that Mesa makes at a cloud and deletes again (ADR-0058, ADR-0060), over the cloud's own program with
//! a sign-in of Mesa's own. The steps are one for all (create.rs, delete.rs); each cloud says how it does its
//! part. Nothing is made before the person's yes, what is made is written down first (made.rs), and only what
//! bears its mark is ever deleted.

mod amazon;
mod create;
mod delete;
mod google;
mod let_in;
mod lost;
pub(super) mod made;
mod microsoft;
mod now;
mod reach;
mod refused;
mod stand;
mod this_mac;
mod tool;

use self::made::{Made, Place};
use self::refused::Refused;
use self::stand::Stand;
use super::own::address::Address;
use super::store::Machine;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub(super) use self::create::answer as create;
pub(super) use self::delete::{answer as delete, sign_out};
pub(super) use self::let_in::answer as let_in;
pub(super) use self::now::read as now;
pub(super) use self::stand::link_json;

/// The user Mesa signs in as. The cloud's own program on the machine makes it, with `sudo`.
const USER: &str = "mesa";

/// What a cloud is called, and what is said of it.
pub struct Words {
    pub id: &'static str,
    pub name: &'static str,
    /// Who runs it, as the pages say it.
    pub short: &'static str,
    /// Who may reach a machine there.
    pub only: &'static str,
    /// What to look at when one does not answer; `@NAME@` is the machine.
    pub silent: &'static str,
    /// The options of `mesa machines create` that say nothing there.
    pub without: &'static [&'static str],
}

pub trait Cloud: Sync {
    fn words(&self) -> &'static Words;
    /// Signs in, in the browser. The person has five minutes.
    fn sign_in(&self) -> Result<(), Refused>;
    /// What there is before anything is made: a sign-in, a way to pay, and what to choose from. It only reads.
    fn look(&self, known: &[Machine]) -> Stand;
    /// Where the machine will be, from what the person chose. It only reads.
    fn place(&self, call: &Call, known: &[Machine]) -> Result<Result<Place, Stand>, Failure>;
    /// Makes its network, closed; the rules of others that let SSH in all the same.
    fn close(&self, name: &str, made: &mut Made) -> Result<Vec<String>, Refused>;
    /// Makes it, unless an earlier run did, and keeps its ids.
    fn make(&self, name: &str, key: &Address, made: &mut Made) -> Result<(), Refused>;
    /// Whether something that costs is there.
    fn costs(&self, name: &str, made: &Made) -> Result<bool, Refused>;
    /// The keys it answers with, as the cloud has them from the machine; none yet, or never.
    fn keys(&self, name: &str, made: &Made) -> Result<Vec<reach::HostKey>, Refused>;
    /// The options of `ssh` that lead there.
    fn way(&self, name: &str, made: &Made) -> Vec<String>;
    /// What its `ssh` said, when that is the cloud's own no.
    fn no(&self, _said: &str, _made: &Made) -> Option<Refused> {
        None
    }
    /// What else goes when it is deleted, as a sentence.
    fn takes(&self, _made: &Made) -> String {
        String::new()
    }
    /// Lets this Mac in, wherever both are now.
    fn let_in(&self, name: &str, made: &mut Made) -> Result<(), Refused>;
    /// Deletes all that Mesa made for it and reads there that it is gone; what is left and free.
    fn gone(&self, name: &str, made: Made) -> Result<Option<String>, Refused>;
    /// The cloud's own page of its machines.
    fn page(&self, made: &Made) -> (&'static str, String);
    /// Takes the sign-in back, when none of `others` needs it.
    fn sign_out(&self, made: &Made, others: &[&Made]);
}

static CLOUDS: [&dyn Cloud; 3] = [&google::Google, &amazon::Amazon, &microsoft::Microsoft];

pub fn known(id: &str) -> Option<&'static dyn Cloud> {
    CLOUDS.into_iter().find(|cloud| cloud.words().id == id)
}

fn find(id: &str) -> Result<&'static dyn Cloud, Failure> {
    known(id).ok_or_else(|| {
        let all: Vec<&str> = CLOUDS.iter().map(|cloud| cloud.words().id).collect();
        Failure::usage(format!("no cloud {id}: {}", all.join(", ")))
    })
}

/// Between two looks at something that a cloud takes a while to have.
fn pause() {
    let test = cfg!(debug_assertions) && std::env::var_os("MESA_TEST_BIN").is_some();
    let ms = if test { 10 } else { 5000 };
    std::thread::sleep(std::time::Duration::from_millis(ms));
}
