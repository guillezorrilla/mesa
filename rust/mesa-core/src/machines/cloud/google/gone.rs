//! Deleting what Mesa made at Google, and reading there that it is gone.

use super::gcloud::Gcloud;
use super::{network, vm};
use crate::machines::cloud::made::{At, Made};
use crate::machines::cloud::now::says;
use crate::machines::cloud::pause;
use crate::machines::cloud::refused::Refused;
use crate::machines::store;

pub fn gone(name: &str, mut made: Made) -> Result<Option<String>, Refused> {
    let google = Gcloud::of(&made.account);
    let free = |made: &Made, refused: Refused| {
        format!(
            "Its network, {}, may still be in the project {}. A network costs nothing. {}",
            made.named(),
            made.project,
            refused.message
        )
    };
    if made.at == Some(At::Network) {
        // Nothing that costs was asked for. In a project of Mesa's own the rest stays with it.
        let left = network::open_up(&google, &made).err();
        return Ok(left
            .filter(|_| made.billing.is_none())
            .map(|refused| free(&made, refused)));
    }
    let mut found = vm::find(&google, name, &made)?;
    let mut seen = made.instance.is_some();
    let mut left = None;
    for more in (0..3).rev() {
        if let Some(vm) = &found.vm {
            seen = true;
            if vm.address.is_some() {
                made.address = vm.address.clone();
                store::keep_made(name, &made)?;
            }
        }
        vm::delete(&google, name, &made, &found)?;
        says(name, "Deleting its network");
        // Without its network a machine that was asked for and is not seen yet cannot be made any more.
        left = network::open_up(&google, &made).err();
        if more == 0 || left.as_ref().is_none_or(|refused| refused.why != "busy") {
            break;
        }
        pause();
        found = vm::find(&google, name, &made)?;
    }
    says(name, "Checking that it is gone");
    let still = vm::find(&google, name, &made)?;
    if still.vm.is_some() || still.disk.is_some() || left.is_some() && !seen {
        return Err(Refused::still_there("Google"));
    }
    if let Some(address) = vm::kept_address(&google, &made)? {
        let message = format!(
            "The machine and its disk are gone, but its address was kept at Google as {address}, which costs money by itself. Mesa did not keep it, so it does not delete it: release it at Google, then look again."
        );
        let url = "https://console.cloud.google.com/networking/addresses/list";
        return Err(Refused::new("address", message).with(("Open the addresses", url)));
    }
    Ok(left.map(|refused| free(&made, refused)))
}
