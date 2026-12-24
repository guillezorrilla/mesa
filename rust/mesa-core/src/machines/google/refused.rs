//! What Google, or its `gcloud`, refused, in a person's words and with the page that mends it. Google does not
//! document most of these texts, so each is known by several, and one nobody knows is shown as it came.

use crate::logs::cloud::gcloud::{INSTALL_URL, words};

pub const BILLING: (&str, &str) = (
    "Open Google Billing",
    "https://console.cloud.google.com/billing",
);
const QUOTAS: (&str, &str) = (
    "Open Google's limits",
    "https://console.cloud.google.com/iam-admin/quotas",
);
const CONSOLE: (&str, &str) = ("Open Google Cloud", "https://console.cloud.google.com");
const GET: (&str, &str) = ("Get gcloud", INSTALL_URL);

#[derive(Debug)]
pub struct Refused {
    /// What it is, by its id.
    pub why: &'static str,
    pub message: String,
    /// The label and the address of the page that mends it.
    pub link: Option<(&'static str, &'static str)>,
}

impl Refused {
    pub fn new(why: &'static str, message: impl Into<String>) -> Refused {
        Refused {
            why,
            message: message.into(),
            link: None,
        }
    }

    pub fn with(mut self, link: (&'static str, &'static str)) -> Refused {
        self.link = Some(link);
        self
    }

    pub fn no_gcloud() -> Refused {
        Refused::new(
            "no-gcloud",
            "Google's tool, gcloud, is not on this Mac yet. Install it from Google, then come back here.",
        )
        .with(GET)
    }

    pub fn slow() -> Refused {
        Refused::new("slow", "Google did not answer in time.")
    }

    pub fn unread() -> Refused {
        Refused::new("unread", "Google gave an answer that Mesa cannot read.")
    }

    pub fn sign_in_ended() -> Refused {
        Refused::new(
            "not-signed-in",
            "The sign-in was not finished in the browser. Try again.",
        )
    }

    /// No active billing account, or one Google does not take.
    pub fn billing(said: &str) -> Refused {
        let more = match said {
            "" => String::new(),
            said => format!(" Google said: {said}"),
        };
        let message = format!(
            "Google did not accept the billing account: it may be closed, or its card may need a look.{more}"
        );
        Refused::new("billing", message).with(BILLING)
    }

    /// What `gcloud` said when it failed on `args`. A name in it says nothing: a project may be called billing.
    pub fn of(said: &str, args: &[&str]) -> Refused {
        let mut low = said.to_lowercase();
        for name in args.iter().filter_map(|arg| arg.strip_prefix("--project=")) {
            low = low.replace(&name.to_lowercase(), "");
        }
        let named = |word: &&str| {
            !word.starts_with("(gcloud.") && !word.contains("projects/") && !word.contains('@')
        };
        let low: Vec<&str> = low.split_whitespace().filter(named).collect();
        let low = low.join(" ");
        let has = |any: &[&str]| any.iter().any(|text| low.contains(text));
        let raw = raw(said);
        // Not "active account" alone: a refusal names the one it was asked as.
        if has(&[
            "reauthenticat",
            "invalid_grant",
            "problem refreshing",
            "currently have an active account",
            "credentialed account",
            "valid credentials",
        ]) {
            return Refused::new(
                "signed-out",
                "Mesa is not signed in to Google any more. Sign in again with the same account.",
            );
        }
        if has(&["terms of service"]) {
            let message = "Google asks you to accept its terms first. Open Google Cloud with this account, say yes there, then try again.";
            return Refused::new("terms", message).with(CONSOLE);
        }
        if has(&["billing quota"]) {
            let message = "This billing account has as many projects as Google allows on it. Take one off it there, or choose a project you have.";
            return Refused::new("billing-full", message).with(BILLING);
        }
        if has(&["project quota", "allowed project"]) {
            let message = "This account has as many projects as Google allows. A deleted one counts for 30 days. Choose a project you have, or ask Google for more.";
            return Refused::new("projects-full", message).with(QUOTAS);
        }
        if has(&["billing"]) {
            return Refused::billing(&raw);
        }
        if has(&["resource_pool_exhausted", "enough resources available"]) {
            let message = "Google has no machine free in this place now. Choose another place, or try again later.";
            return Refused::new("place-full", message);
        }
        if has(&["quota"]) && has(&["networks", "subnetworks"]) {
            let message = "This project has as many networks as Google allows it, and Mesa gives each machine one of its own. Choose a new project, or ask Google for more.";
            return Refused::new("networks-full", message).with(QUOTAS);
        }
        if has(&["quota"]) {
            let message = format!(
                "This account may not have more of these in this place. Choose another place, or ask Google for more. Google said: {raw}"
            );
            return Refused::new("quota", message).with(QUOTAS);
        }
        if has(&["constraints/", "constraint ", "orgpolicy"]) {
            let message = format!(
                "A rule of your organization at Google does not allow this. Ask whoever runs it. Google said: {raw}"
            );
            return Refused::new("policy", message);
        }
        if has(&["already exists", "already in use"]) {
            return Refused::new("exists", raw);
        }
        if has(&["was not found", "not_found"]) {
            return Refused::new("missing", raw);
        }
        if has(&["being used by", "is not ready", "in use"]) {
            return Refused::new("busy", raw);
        }
        if has(&[
            "service_disabled",
            "has not been used in project",
            "api not enabled",
            "not enabled on project",
        ]) {
            return Refused::new("service-off", raw);
        }
        if has(&["permission", "not authorized", "403"]) {
            let message = format!(
                "This Google account may not do that. Ask whoever runs the project, or use another account or a new project. Google said: {raw}"
            );
            return Refused::new("permission", message);
        }
        Refused::new("other", format!("Google refused: {raw}"))
    }
}

/// The error itself, in one line without the command it names, an address of an account, or what a terminal obeys.
fn raw(said: &str) -> String {
    let error = said.find("ERROR").map_or(said, |at| &said[at..]);
    let first = words(error);
    let mut text = first.clone();
    if first.ends_with(':') {
        let next = error
            .lines()
            .skip(1)
            .map(|line| line.trim().trim_start_matches("- "));
        if let Some(next) = next.into_iter().find(|line| !line.is_empty()) {
            text = next.to_owned();
        }
    }
    let shown = text
        .split_whitespace()
        .map(|word| match word.contains('@') {
            true => "(an account)",
            false => word,
        });
    let shown: Vec<&str> = shown.collect();
    crate::machines::link::plain(&shown.join(" "))
        .chars()
        .take(300)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_refusal_has_its_own_words() {
        for (said, why) in [
            (
                "ERROR: (gcloud.projects.create) Callers must accept Terms of Service",
                "terms",
            ),
            (
                "ERROR: (gcloud.billing.projects.link) FAILED_PRECONDITION: Cloud billing quota exceeded",
                "billing-full",
            ),
            (
                "ERROR: (gcloud.projects.create) RESOURCE_EXHAUSTED: You have exceeded your allowed project quota",
                "projects-full",
            ),
            (
                "ERROR: (gcloud.services.enable) FAILED_PRECONDITION: Billing account for project '1' is not found. UREQ_PROJECT_BILLING_NOT_FOUND",
                "billing",
            ),
            (
                "ERROR: (gcloud.compute.instances.create) Could not fetch resource:\n - ZONE_RESOURCE_POOL_EXHAUSTED",
                "place-full",
            ),
            (
                "ERROR: (gcloud.compute.networks.create) Could not fetch resource:\n - Quota 'NETWORKS' exceeded.  Limit: 5.0 globally.",
                "networks-full",
            ),
            (
                "ERROR: (gcloud.compute.instances.create) Could not fetch resource:\n - Quota 'CPUS' exceeded.  Limit: 1.0 in region x.",
                "quota",
            ),
            (
                "ERROR: (gcloud.compute.instances.create) Could not fetch resource:\n - Constraint constraints/compute.vmExternalIpAccess violated for project x.",
                "policy",
            ),
            (
                "ERROR: (gcloud.compute.instances.create) Could not fetch resource:\n - The resource 'projects/x/zones/y/instances/z' already exists",
                "exists",
            ),
            (
                "ERROR: (gcloud.compute.networks.delete) Could not fetch resource:\n - The resource 'projects/x/global/networks/z' was not found",
                "missing",
            ),
            (
                "ERROR: (gcloud.compute.instances.create) Could not fetch resource:\n - Required 'compute.instances.create' permission for 'projects/x'",
                "permission",
            ),
            (
                "ERROR: (gcloud.auth) There was a problem refreshing your current auth tokens: invalid_grant",
                "signed-out",
            ),
            ("ERROR: (gcloud.x) low tide", "other"),
            (
                "ERROR: (gcloud.compute.networks.create) The resource 'projects/acme-billing/global/networks/quota' already exists",
                "exists",
            ),
            (
                "ERROR: (gcloud.compute.networks.delete) The network was not found in acme-billing",
                "missing",
            ),
            (
                "ERROR: (gcloud.compute.networks.create) billing@tide.example does not have permission",
                "permission",
            ),
            (
                "ERROR: (gcloud.billing.accounts.list) The caller does not have permission",
                "permission",
            ),
        ] {
            assert_eq!(
                Refused::of(said, &["--project=acme-billing"]).why,
                why,
                "{said}"
            );
        }
    }

    #[test]
    fn what_google_said_is_one_plain_line() {
        let said = "Created [x].\nERROR: (gcloud.compute.instances.create) Could not fetch resource:\n - low\u{1b} tide for [otter@tide.example]\n";
        assert_eq!(raw(said), "low tide for (an account)");
    }
}
