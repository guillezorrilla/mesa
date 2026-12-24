//! Amazon (ADR-0060), over its own `aws`: a closed group for the machine alone, and SSH from this Mac's address
//! alone. A sign-in there ends after twelve hours at most, so reaching the machine does not need one.

mod aws;
mod look;
mod network;
mod refused;
mod vm;

use self::aws::Aws;
use super::made::{Made, Place};
use super::reach::HostKey;
use super::refused::Refused;
use super::stand::Stand;
use super::{Cloud, Words, this_mac};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::machines::own::address::Address;
use crate::machines::store::Machine;

pub struct Amazon;

impl Cloud for Amazon {
    fn words(&self) -> &'static Words {
        &Words {
            id: "aws",
            name: "Amazon Web Services",
            short: "Amazon",
            only: "this Mac's address",
            silent: this_mac::SILENT,
            without: &["project", "billing", "open-network"],
        }
    }

    fn sign_in(&self) -> Result<(), Refused> {
        aws::sign_in()
    }

    fn look(&self, known: &[Machine]) -> Stand {
        look::look(known)
    }

    fn place(&self, call: &Call, known: &[Machine]) -> Result<Result<Place, Stand>, Failure> {
        look::place(call, known)
    }

    fn close(&self, _name: &str, made: &mut Made) -> Result<Vec<String>, Refused> {
        network::close(&Aws::of(made)?, made)?;
        Ok(Vec::new())
    }

    fn make(&self, name: &str, key: &Address, made: &mut Made) -> Result<(), Refused> {
        vm::create(&Aws::of(made)?, name, key, made)
    }

    fn costs(&self, _name: &str, made: &Made) -> Result<bool, Refused> {
        let found = vm::find(&Aws::of(made)?, made)?;
        Ok(found.vm.is_some() || !found.disks.is_empty())
    }

    fn keys(&self, _name: &str, made: &Made) -> Result<Vec<HostKey>, Refused> {
        vm::keys(&Aws::of(made)?, made)
    }

    fn way(&self, name: &str, made: &Made) -> Vec<String> {
        this_mac::way(name, made)
    }

    fn let_in(&self, name: &str, made: &mut Made) -> Result<(), Refused> {
        let aws = Aws::of(made)?;
        made.address = Some(vm::address(&aws, name, made)?);
        network::close(&aws, made)
    }

    fn gone(&self, name: &str, made: Made) -> Result<Option<String>, Refused> {
        vm::gone(&Aws::of(&made)?, name, made)
    }

    fn page(&self, made: &Made) -> (&'static str, String) {
        let zone = &made.zone;
        let page =
            format!("https://{zone}.console.aws.amazon.com/ec2/home?region={zone}#Instances:");
        ("Open it at Amazon", page)
    }

    fn sign_out(&self, _made: &Made, others: &[&Made]) {
        if others.is_empty() {
            aws::sign_out();
        }
    }
}
