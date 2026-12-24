//! Google's own `gcloud`, run with a folder of Mesa's own (ADR-0058): the person's other sign-ins and settings
//! are neither read nor changed, and it never waits for an answer.

use serde_json::Value;

use super::refused;
use crate::machines::cloud::made::{Made, plain};
use crate::machines::cloud::refused::Refused;
use crate::machines::cloud::tool::Tool;
use crate::shared::process::Ran;

const GCLOUD: Tool = Tool {
    program: "gcloud",
    short: "Google",
    get: refused::GET,
    folder: ".google",
    // The Python it runs on stays theirs.
    theirs: |name| {
        name == "GOOGLE_APPLICATION_CREDENTIALS"
            || name.starts_with("CLOUDSDK_") && !name.starts_with("CLOUDSDK_PYTHON")
    },
    settings: &[
        "CLOUDSDK_CONFIG=@",
        "CLOUDSDK_CORE_DISABLE_PROMPTS=1",
        "CLOUDSDK_CORE_SHOULD_PROMPT_TO_ENABLE_API=false",
        "CLOUDSDK_CORE_DISABLE_USAGE_REPORTING=true",
        "CLOUDSDK_COMPONENT_MANAGER_DISABLE_UPDATE_CHECK=true",
        "CLOUDSDK_SURVEY_DISABLE_PROMPTS=true",
    ],
};

fn read(ran: &Ran) -> Result<Value, Refused> {
    // A list it could not read whole is no list: what is missing may be what costs.
    if ran.stderr.contains("requests did not succeed") {
        return Err(Refused::unread("Google"));
    }
    GCLOUD.read(ran)
}

/// Signs in, in the browser. The person has five minutes.
pub fn sign_in() -> Result<(), Refused> {
    let ran = GCLOUD.ran(&["auth", "login", "--brief"])?;
    match ran.ok {
        true => Ok(()),
        false => Err(Refused::sign_in_ended()),
    }
}

/// The account that is signed in.
pub fn account() -> Result<Option<String>, Refused> {
    let args = ["auth", "list", "--filter=status:ACTIVE", "--format=json"];
    let ran = GCLOUD.ran(&args)?;
    if !ran.ok {
        return Err(refused::of(&ran.stderr, &args));
    }
    let account = read(&ran)?[0]["account"].as_str().map(str::to_owned);
    Ok(account.filter(|account| plain(account)))
}

/// `gcloud` as one account.
pub struct Gcloud {
    account: String,
}

impl Gcloud {
    pub fn of(account: &str) -> Gcloud {
        Gcloud {
            account: format!("--account={account}"),
        }
    }

    fn ran(&self, args: &[&str]) -> Result<Ran, Refused> {
        let ran = GCLOUD.ran(&[args, &[&self.account]].concat())?;
        match ran.ok {
            true => Ok(ran),
            false => Err(refused::of(&ran.stderr, args)),
        }
    }

    pub fn run(&self, args: &[&str]) -> Result<(), Refused> {
        self.ran(args).map(drop)
    }

    pub fn json(&self, args: &[&str]) -> Result<Value, Refused> {
        read(&self.ran(&[args, &["--format=json"]].concat())?)
    }

    pub fn list(&self, args: &[&str]) -> Result<Vec<Value>, Refused> {
        match self.json(args)? {
            Value::Array(all) => Ok(all),
            _ => Err(Refused::unread("Google")),
        }
    }

    /// Takes the sign-in back at Google and off this Mac.
    pub fn sign_out(self) {
        let account = self.account.trim_start_matches("--account=");
        let _ = GCLOUD.ran(&["auth", "revoke", account]);
    }

    /// Every one of Mesa's: also of an account that was signed in and then not chosen.
    pub fn sign_out_all() {
        let _ = GCLOUD.ran(&["auth", "revoke", "--all"]);
    }
}

/// The command that is SSH's way to the machine: Google's gateway.
pub fn tunnel(name: &str, made: &Made) -> Vec<String> {
    GCLOUD.line(&[
        "compute",
        "start-iap-tunnel",
        name,
        "22",
        "--listen-on-stdin",
        &format!("--project={}", made.project),
        &format!("--zone={}", made.zone),
        &format!("--account={}", made.account),
        "--verbosity=warning",
    ])
}
