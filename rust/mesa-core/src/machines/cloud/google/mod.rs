//! Google (ADR-0058), over its own `gcloud`: a network and a project of the machine's own, and SSH through
//! Google's gateway alone.

mod begin;
mod gcloud;
mod gone;
mod look;
mod network;
mod places;
mod projects;
mod reach;
mod refused;
mod vm;

use self::gcloud::Gcloud;
use super::made::{Made, Place};
use super::reach::HostKey;
use super::refused::Refused;
use super::stand::Stand;
use super::{Cloud, Words};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::machines::own::address::Address;
use crate::machines::store::Machine;

pub struct Google;

impl Cloud for Google {
    fn words(&self) -> &'static Words {
        &Words {
            id: "google",
            name: "Google Cloud",
            short: "Google",
            only: "Google's own gateway",
            silent: "@NAME@ does not answer through Google's gateway. Is it on at Google, and is Mesa still signed in there? mesa machines create google --sign-in signs in again.",
            without: &[],
        }
    }

    fn sign_in(&self) -> Result<(), Refused> {
        gcloud::sign_in()
    }

    fn look(&self, known: &[Machine]) -> Stand {
        look::look(known)
    }

    fn place(&self, call: &Call, known: &[Machine]) -> Result<Result<Place, Stand>, Failure> {
        begin::place(call, known)
    }

    fn close(&self, name: &str, made: &mut Made) -> Result<Vec<String>, Refused> {
        network::close(&Gcloud::of(&made.account), name, made)
    }

    fn make(&self, name: &str, key: &Address, made: &mut Made) -> Result<(), Refused> {
        vm::create(&Gcloud::of(&made.account), name, key, made)
    }

    fn costs(&self, name: &str, made: &Made) -> Result<bool, Refused> {
        let found = vm::find(&Gcloud::of(&made.account), name, made)?;
        Ok(found.vm.is_some() || found.disk.is_some())
    }

    fn keys(&self, name: &str, made: &Made) -> Result<Vec<HostKey>, Refused> {
        reach::published(name, made)
    }

    fn way(&self, name: &str, made: &Made) -> Vec<String> {
        vec![reach::gateway(name, made)]
    }

    fn no(&self, said: &str, made: &Made) -> Option<Refused> {
        reach::no(said, made)
    }

    fn let_in(&self, name: &str, _made: &mut Made) -> Result<(), Refused> {
        let message = format!(
            "{name} is reached through Google's gateway from anywhere, so there is nothing to change. When it does not answer, sign in again: mesa machines create google --sign-in"
        );
        Err(Refused::new("gateway", message))
    }

    fn gone(&self, name: &str, made: Made) -> Result<Option<String>, Refused> {
        gone::gone(name, made)
    }

    fn page(&self, made: &Made) -> (&'static str, String) {
        let page = "https://console.cloud.google.com/compute/instances?project=";
        ("Open it at Google", format!("{page}{}", made.project))
    }

    fn sign_out(&self, made: &Made, others: &[&Made]) {
        if others.is_empty() {
            Gcloud::sign_out_all();
        } else if !others.iter().any(|other| other.account == made.account) {
            Gcloud::of(&made.account).sign_out();
        }
    }
}
