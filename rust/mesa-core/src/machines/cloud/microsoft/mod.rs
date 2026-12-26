//! Microsoft (ADR-0060), over its own `az`: a resource group with all of the machine's, which goes as a whole, and
//! SSH from this Mac's address alone.

mod az;
mod look;
mod network;
mod refused;
mod vm;

use self::az::Az;
use super::made::{Made, Place};
use super::reach::HostKey;
use super::refused::Refused;
use super::stand::Stand;
use super::{Cloud, Words, this_mac};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::machines::own::address::Address;
use crate::machines::store::Machine;

pub struct Microsoft;

impl Cloud for Microsoft {
    fn words(&self) -> &'static Words {
        &Words {
            id: "azure",
            name: "Microsoft Azure",
            short: "Microsoft",
            only: "this Mac's address",
            silent: this_mac::SILENT,
            without: &["project", "open-network"],
        }
    }

    fn sign_in(&self) -> Result<(), Refused> {
        az::sign_in()
    }

    fn look(&self, known: &[Machine]) -> Stand {
        look::look(known)
    }

    fn place(&self, call: &Call, _known: &[Machine]) -> Result<Result<Place, Stand>, Failure> {
        look::place(call)
    }

    fn close(&self, _name: &str, made: &mut Made) -> Result<Vec<String>, Refused> {
        network::make(&Az::of(made), made)?;
        Ok(Vec::new())
    }

    fn make(&self, name: &str, key: &Address, made: &mut Made) -> Result<(), Refused> {
        vm::create(&Az::of(made), name, key, made)
    }

    fn costs(&self, _name: &str, made: &Made) -> Result<bool, Refused> {
        network::costs(&Az::of(made), made)
    }

    fn keys(&self, name: &str, made: &Made) -> Result<Vec<HostKey>, Refused> {
        vm::keys(&Az::of(made), name, made)
    }

    fn way(&self, name: &str, made: &Made) -> Vec<String> {
        this_mac::way(name, made)
    }

    fn takes(&self, made: &Made) -> String {
        format!(
            " All in its resource group {} goes, also what others put there.",
            made.named()
        )
    }

    fn let_in(&self, name: &str, made: &mut Made) -> Result<(), Refused> {
        let az = Az::of(made);
        made.address = Some(vm::address(&az, name, made)?);
        network::let_in(&az, made)
    }

    fn gone(&self, _name: &str, made: Made) -> Result<Option<String>, Refused> {
        network::delete(&Az::of(&made), &made)?;
        Ok(None)
    }

    fn page(&self, made: &Made) -> (&'static str, String) {
        let page = format!(
            "https://portal.azure.com/#resource/subscriptions/{}/resourceGroups/{}/overview",
            made.project,
            made.named()
        );
        ("Open it at Microsoft", page)
    }

    fn sign_out(&self, _made: &Made, others: &[&Made]) {
        if others.is_empty() {
            az::sign_out();
        }
    }
}
