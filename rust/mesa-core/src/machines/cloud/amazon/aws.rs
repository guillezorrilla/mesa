//! Amazon's own `aws`, run with a folder of Mesa's own.

use serde_json::Value;

use super::refused;
use crate::machines::cloud::made::Made;
use crate::machines::cloud::refused::Refused;
use crate::machines::cloud::tool::Tool;

const AWS: Tool = Tool {
    program: "aws",
    short: "Amazon",
    get: refused::GET,
    folder: ".aws",
    // The certificates of a company's network stay theirs.
    theirs: |name| name.starts_with("AWS_") && name != "AWS_CA_BUNDLE",
    settings: &[
        "AWS_CONFIG_FILE=@/config",
        "AWS_SHARED_CREDENTIALS_FILE=@/credentials",
        "AWS_LOGIN_CACHE_DIRECTORY=@/login",
        "AWS_EC2_METADATA_DISABLED=true",
        "AWS_REGION=us-east-1",
        "AWS_PAGER=",
        "AWS_CLI_AUTO_PROMPT=off",
        "AWS_CLI_ERROR_FORMAT=legacy",
        "AWS_CLI_AGENT_TOOLKIT_HINT_DISABLED=true",
    ],
};

/// Signs in, in the browser. An earlier sign-in goes first: `aws` would ask whether to write over it.
pub fn sign_in() -> Result<(), Refused> {
    sign_out();
    let ran = AWS.ran(&["login", "--region", "us-east-1"])?;
    if ran.ok {
        return Ok(());
    }
    let refused = refused::of(&ran.stderr);
    Err(match refused.why {
        "old-tool" | "login-permission" => refused,
        _ => Refused::sign_in_ended(),
    })
}

/// Takes Mesa's sign-in off this Mac. Amazon ends it by itself within twelve hours.
pub fn sign_out() {
    let folder = AWS.folder();
    let _ = std::fs::remove_file(folder.join("config"));
    let _ = std::fs::remove_dir_all(folder.join("login"));
}

/// Asks for JSON; null when Amazon said nothing.
pub fn json(args: &[&str]) -> Result<Value, Refused> {
    let ran = AWS.ran(&[args, &["--output", "json"]].concat())?;
    match ran.ok {
        true => AWS.read(&ran),
        false => Err(refused::of(&ran.stderr)),
    }
}

/// Who is signed in.
pub struct Who {
    /// The number of the account.
    pub account: String,
    /// The same with the name of the user, for a person to know it by.
    pub shown: String,
}

pub fn who() -> Result<Who, Refused> {
    let said = json(&["sts", "get-caller-identity"])?;
    let text = |key: &str| said[key].as_str().unwrap_or_default();
    let account = text("Account").to_owned();
    if account.len() != 12 || !account.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Refused::unread("Amazon"));
    }
    let user = text("Arn").rsplit([':', '/']).next().unwrap_or_default();
    let shown = match crate::machines::link::plain(user) {
        user if user.is_empty() => account.clone(),
        user => format!("{user} in {account}"),
    };
    Ok(Who { account, shown })
}

/// `aws` in the place of one machine, signed in to its account: in another one Amazon would show nothing, and
/// what is there and costs would seem gone.
pub struct Aws {
    region: String,
}

impl Aws {
    pub fn of(made: &Made) -> Result<Aws, Refused> {
        if who()?.account != made.account {
            let message = format!(
                "Mesa is signed in to another account at Amazon. Sign in again to {}, where this machine is.",
                made.account
            );
            return Err(Refused::new("signed-out", message));
        }
        Ok(Aws {
            region: made.zone.clone(),
        })
    }

    pub fn ec2(&self, args: &[&str]) -> Result<Value, Refused> {
        self.ask(&[&["ec2"], args].concat())
    }

    pub fn ask(&self, args: &[&str]) -> Result<Value, Refused> {
        json(&[args, &["--region", &self.region]].concat())
    }

    /// The things of a list with Mesa's mark, under `key`.
    pub fn marked(&self, what: &str, key: &str, made: &Made) -> Result<Vec<Value>, Refused> {
        let filter = format!("Name=tag:mesa,Values={}", made.mark);
        let said = self.ec2(&[what, "--filters", &filter])?;
        let all = said[key].as_array().cloned();
        all.ok_or_else(|| Refused::unread("Amazon"))
    }
}
