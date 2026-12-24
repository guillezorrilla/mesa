//! Microsoft's own `az`, run with a folder of Mesa's own.

use serde_json::Value;

use super::refused;
use crate::machines::cloud::made::Made;
use crate::machines::cloud::refused::Refused;
use crate::machines::cloud::tool::Tool;

const AZ: Tool = Tool {
    program: "az",
    short: "Microsoft",
    get: refused::GET,
    folder: ".azure",
    theirs: |name| name.starts_with("AZURE_"),
    settings: &[
        "AZURE_CONFIG_DIR=@",
        "AZURE_CORE_COLLECT_TELEMETRY=no",
        "AZURE_CORE_ONLY_SHOW_ERRORS=yes",
        "AZURE_CORE_DISABLE_CONFIRM_PROMPT=yes",
        "AZURE_CORE_LOGIN_EXPERIENCE_V2=off",
        "AZURE_CORE_ENABLE_BROKER_ON_MAC=false",
        "AZURE_CORE_SURVEY_MESSAGE=no",
        "AZURE_EXTENSION_USE_DYNAMIC_INSTALL=no",
    ],
};

/// Signs in, in the browser. An earlier sign-in goes first: `az` would keep both, and a machine could be paid for by
/// the account the person just turned away from.
pub fn sign_in() -> Result<(), Refused> {
    sign_out();
    // Also an account without a subscription, which is then said.
    let ran = AZ.ran(&["login", "--allow-no-subscriptions", "--output", "none"])?;
    match ran.ok {
        true => Ok(()),
        false => Err(Refused::sign_in_ended()),
    }
}

/// Takes every sign-in of Mesa's off this Mac.
pub fn sign_out() {
    let _ = AZ.ran(&["account", "clear"]);
}

/// Asks for JSON; null when Microsoft said nothing.
pub fn json(args: &[&str]) -> Result<Value, Refused> {
    let ran = AZ.ran(&[args, &["--output", "json"]].concat())?;
    match ran.ok {
        true => AZ.read(&ran),
        false => Err(refused::of(&ran.stderr)),
    }
}

/// `az` in the subscription of one machine. One that the sign-in does not have is refused by `az` itself.
pub struct Az {
    subscription: String,
}

impl Az {
    pub fn of(made: &Made) -> Az {
        Az {
            subscription: made.project.clone(),
        }
    }

    pub fn ask(&self, args: &[&str]) -> Result<Value, Refused> {
        json(&[args, &["--subscription", &self.subscription]].concat())
    }
}
