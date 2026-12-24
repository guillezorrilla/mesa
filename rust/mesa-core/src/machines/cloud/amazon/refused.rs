//! What Amazon, or its `aws`, refused, in a person's words and with the page that mends it.

use crate::machines::cloud::refused::{Page, Refused, plain};

pub const GET: Page = (
    "Get the AWS CLI",
    "https://docs.aws.amazon.com/cli/latest/userguide/getting-started-install.html",
);
pub const BILLING: Page = (
    "Open Amazon Billing",
    "https://console.aws.amazon.com/costmanagement/",
);
const QUOTAS: Page = (
    "Open Amazon's limits",
    "https://console.aws.amazon.com/servicequotas/home",
);

/// What `aws` said when it failed.
pub fn of(said: &str) -> Refused {
    let has = |any: &[&str]| any.iter().any(|text| said.contains(text));
    let raw = plain(&said[said.find("An error occurred").unwrap_or(0)..]);
    if has(&["invalid choice"]) {
        let message = "Amazon's tool, aws, is too old on this Mac to sign in in the browser. Update it to 2.32 or later, then come back here.";
        return Refused::new("old-tool", message).with(GET);
    }
    if has(&["signin:"]) {
        let message = "This user may not sign in from a tool at Amazon. Whoever runs the account can give it the policy SignInLocalDevelopmentAccess.";
        return Refused::new("login-permission", message);
    }
    if has(&[
        "aws login",
        "Unable to locate credentials",
        "login session token",
        "(ExpiredToken",
        "(InvalidClientTokenId)",
        "(AuthFailure)",
        "(RequestExpired)",
    ]) {
        return Refused::signed_out("Amazon");
    }
    if has(&["(PendingVerification)", "(OptInRequired)"]) {
        let message = "Amazon is still checking this account. Look there that nothing is missing. A new account can take up to a day.";
        return Refused::new("billing", message).with(BILLING);
    }
    if has(&["(Blocked)", "credit card", "payment", "Payment"]) {
        let message = format!("Amazon did not accept how this account pays. Amazon said: {raw}");
        return Refused::new("billing", message).with(BILLING);
    }
    if has(&["Free Tier"]) {
        let message = "Amazon's free plan does not allow a machine with the memory Mesa needs. It takes the paid plan.";
        return Refused::new("billing", message).with(BILLING);
    }
    if has(&["(UnauthorizedOperation)", "(AccessDenied"]) {
        let message = format!(
            "This sign-in may not do that at Amazon. Ask whoever runs the account. Amazon said: {raw}"
        );
        return Refused::new("permission", message);
    }
    if !has(&["(RequestLimitExceeded)"]) && has(&["LimitExceeded)"]) {
        let message = format!(
            "This account may not have more of these in this place. Choose another place, or ask Amazon for more. Amazon said: {raw}"
        );
        return Refused::new("quota", message).with(QUOTAS);
    }
    if has(&["(InsufficientInstanceCapacity)", "(Unsupported)"]) {
        return Refused::place_full("Amazon");
    }
    if has(&["(VPCIdNotSpecified)"]) {
        let message = "This account has no default network in this place. Choose another place.";
        return Refused::new("no-network", message);
    }
    if has(&["(IdempotentInstanceTerminated)"]) {
        return Refused::new("not-started", NOT_STARTED);
    }
    if has(&[".Duplicate)"]) {
        return Refused::new("exists", raw);
    }
    if has(&[".NotFound)", ".Malformed)"]) {
        return Refused::new("missing", raw);
    }
    if has(&["(DependencyViolation)"]) {
        return Refused::new("busy", raw);
    }
    Refused::new("other", format!("Amazon refused: {raw}"))
}

/// Amazon can take a machine and end it at once, over a limit for one.
pub const NOT_STARTED: &str = "Amazon took the machine and ended it at once. Choose again.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_refusal_has_its_own_words() {
        let at = |code: &str| {
            format!(
                "\nAn error occurred ({code}) when calling the RunInstances operation: low tide"
            )
        };
        for (said, why) in [
            ("aws: error: argument command: Found invalid choice 'login'".to_owned(), "old-tool"),
            ("Your session has expired. Please reauthenticate using 'aws login'.".to_owned(), "signed-out"),
            ("Unable to locate credentials. You can configure credentials by running \"aws login\".".to_owned(), "signed-out"),
            ("You may be missing permission for the 'signin:CreateOAuth2Token' action.".to_owned(), "login-permission"),
            (at("PendingVerification"), "billing"),
            (at("UnauthorizedOperation"), "permission"),
            (at("VcpuLimitExceeded"), "quota"),
            (at("RequestLimitExceeded"), "other"),
            (at("InsufficientInstanceCapacity"), "place-full"),
            (at("InvalidPermission.Duplicate"), "exists"),
            (at("InvalidGroup.NotFound"), "missing"),
            (at("DependencyViolation"), "busy"),
        ] {
            assert_eq!(of(&said).why, why, "{said}");
        }
    }
}
