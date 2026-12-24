//! What Microsoft, or its `az`, refused, in a person's words and with the page that mends it.

use crate::machines::cloud::refused::{Page, Refused, plain};

pub const GET: Page = (
    "Get the Azure CLI",
    "https://learn.microsoft.com/en-us/cli/azure/install-azure-cli-macos",
);
pub const BILLING: Page = (
    "Open Microsoft Subscriptions",
    "https://portal.azure.com/#view/Microsoft_Azure_Billing/SubscriptionsBlade",
);
const QUOTAS: Page = (
    "Open Microsoft's limits",
    "https://portal.azure.com/#view/Microsoft_Azure_Capacity/QuotaMenuBlade/~/myQuotas",
);

/// What `az` said when it failed.
pub fn of(said: &str) -> Refused {
    let has = |any: &[&str]| any.iter().any(|text| said.contains(text));
    let raw = plain(&said[said.find("ERROR").unwrap_or(0)..]);
    if has(&[
        "az login",
        "AADSTS",
        "Interactive authentication is needed",
        "Check the spelling and casing",
        "doesn't exist in cloud",
    ]) {
        return Refused::signed_out("Microsoft");
    }
    if has(&[
        "DisabledSubscription",
        "SubscriptionNotFound",
        "SubscriptionNotEnabled",
    ]) {
        let message = "This subscription is turned off at Microsoft, so nothing can be made or deleted in it.";
        return Refused::new("billing", message).with(BILLING);
    }
    if has(&["payment", "Payment", "credit card"]) {
        let message =
            format!("Microsoft did not accept how this subscription pays. Microsoft said: {raw}");
        return Refused::new("billing", message).with(BILLING);
    }
    if has(&["RequestDisallowedByPolicy"]) {
        let message = format!(
            "A rule of your organization at Microsoft does not allow this. Ask whoever runs it. Microsoft said: {raw}"
        );
        return Refused::new("policy", message);
    }
    if has(&["AuthorizationFailed"]) {
        let message = format!(
            "This sign-in may not do that at Microsoft. Ask whoever runs the subscription. Microsoft said: {raw}"
        );
        return Refused::new("permission", message);
    }
    if has(&["QuotaExceeded", "quota", "Quota"]) {
        let message = format!(
            "This subscription may not have more of these in this place. Choose another place, or ask Microsoft for more. Microsoft said: {raw}"
        );
        return Refused::new("quota", message).with(QUOTAS);
    }
    if has(&["SkuNotAvailable", "not available", "AllocationFailed"]) {
        return Refused::place_full("Microsoft");
    }
    if has(&["NotFound", "not found"]) {
        return Refused::new("missing", raw);
    }
    Refused::new("other", format!("Microsoft refused: {raw}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_refusal_has_its_own_words() {
        for (said, why) in [
            (
                "ERROR: Please run 'az login' to setup account.",
                "signed-out",
            ),
            (
                "ERROR: AADSTS700082: The refresh token has expired",
                "signed-out",
            ),
            (
                "ERROR: Subscription 'x' not found. Check the spelling and casing and try again.",
                "signed-out",
            ),
            ("ERROR: (DisabledSubscription) read only", "billing"),
            ("ERROR: (RequestDisallowedByPolicy) no", "policy"),
            ("ERROR: (AuthorizationFailed) no", "permission"),
            ("ERROR: (QuotaExceeded) cores", "quota"),
            ("ERROR: (SkuNotAvailable) size", "place-full"),
            ("ERROR: (ResourceGroupNotFound) x", "missing"),
            ("ERROR: low tide", "other"),
        ] {
            assert_eq!(of(said).why, why, "{said}");
        }
    }
}
