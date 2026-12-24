//! Google's own `gcloud`, run with a folder of Mesa's own (ADR-0056): the person's other sign-ins and settings
//! are neither read nor changed, and it never waits for an answer.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::refused::Refused;
use crate::cli::output::Failure;
use crate::shared::process::{Ran, program, run_line};
use crate::vault::kept_git::private_folder;

/// How long a call may take: turning on a service and making a machine take minutes.
const SECONDS: u64 = 300;

/// It asks nothing, turns nothing on by itself and tells nobody.
const SILENT: [&str; 5] = [
    "CLOUDSDK_CORE_DISABLE_PROMPTS=1",
    "CLOUDSDK_CORE_SHOULD_PROMPT_TO_ENABLE_API=false",
    "CLOUDSDK_CORE_DISABLE_USAGE_REPORTING=true",
    "CLOUDSDK_COMPONENT_MANAGER_DISABLE_UPDATE_CHECK=true",
    "CLOUDSDK_SURVEY_DISABLE_PROMPTS=true",
];

/// Where the sign-in is, for this user alone.
pub fn folder() -> PathBuf {
    Path::new(&crate::profile::context::home()).join(".mesa/.google")
}

/// Whether a variable of the person's would change what `gcloud` does. The Python it runs on stays theirs.
fn theirs(name: &str) -> bool {
    name == "GOOGLE_APPLICATION_CREDENTIALS"
        || name.starts_with("CLOUDSDK_") && !name.starts_with("CLOUDSDK_PYTHON")
}

/// The command line of `gcloud` with `args`.
pub fn line(args: &[&str]) -> Vec<String> {
    let mut words = vec![program("/usr/bin/env")];
    let names = std::env::vars_os().filter_map(|(name, _)| name.into_string().ok());
    for name in names.filter(|name| theirs(name)) {
        words.extend(["-u".to_owned(), name]);
    }
    words.push(format!("CLOUDSDK_CONFIG={}", folder().display()));
    words.extend(
        SILENT
            .iter()
            .chain(&["gcloud"])
            .chain(args)
            .map(|word| (*word).to_owned()),
    );
    words
}

fn ran(args: &[&str], seconds: u64) -> Result<Ran, Refused> {
    // A managed config that cannot be used stops what leaves this Mac.
    crate::profile::managed::current()?;
    private_folder(&folder())?;
    if !crate::shared::programs::which::on_path("gcloud") {
        return Err(Refused::no_gcloud());
    }
    run_line(&line(args), seconds, b"").ok_or_else(Refused::slow)
}

fn read(ran: &Ran) -> Result<Value, Refused> {
    // A list it could not read whole is no list: what is missing may be what costs.
    if ran.stderr.contains("requests did not succeed") {
        return Err(Refused::unread());
    }
    serde_json::from_str(&ran.stdout).map_err(|_| Refused::unread())
}

/// Signs in, in the browser. The person has five minutes.
pub fn sign_in() -> Result<(), Refused> {
    let ran = ran(&["auth", "login", "--brief"], SECONDS)?;
    match ran.ok {
        true => Ok(()),
        false => Err(Refused::sign_in_ended()),
    }
}

/// The account that is signed in.
pub fn account() -> Result<Option<String>, Refused> {
    let args = ["auth", "list", "--filter=status:ACTIVE", "--format=json"];
    let ran = ran(&args, SECONDS)?;
    if !ran.ok {
        return Err(Refused::of(&ran.stderr, &args));
    }
    let account = read(&ran)?[0]["account"].as_str().map(str::to_owned);
    Ok(account.filter(|account| super::made::plain(account)))
}

/// Between two looks at something that Google takes a while to have.
pub fn pause() {
    let test = cfg!(debug_assertions) && std::env::var_os("MESA_TEST_BIN").is_some();
    let ms = if test { 10 } else { 5000 };
    std::thread::sleep(std::time::Duration::from_millis(ms));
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
        let ran = ran(&[args, &[&self.account]].concat(), SECONDS)?;
        match ran.ok {
            true => Ok(ran),
            false => Err(Refused::of(&ran.stderr, args)),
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
            _ => Err(Refused::unread()),
        }
    }

    /// Takes the sign-in back at Google and off this Mac.
    pub fn sign_out(self) {
        let account = self.account.trim_start_matches("--account=");
        let _ = ran(&["auth", "revoke", account], SECONDS);
    }

    /// Every one of Mesa's: also of an account that was signed in and then not chosen.
    pub fn sign_out_all() {
        let _ = ran(&["auth", "revoke", "--all"], SECONDS);
    }
}

/// The command that is SSH's way to the machine: Google's gateway.
pub fn tunnel(name: &str, made: &super::made::Made) -> Vec<String> {
    line(&[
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

impl From<Failure> for Refused {
    fn from(failure: Failure) -> Refused {
        Refused::new("failed", failure.message)
    }
}
