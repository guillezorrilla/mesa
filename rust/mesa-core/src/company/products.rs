//! The device management products the guide has steps for, from each vendor's own documents, read on
//! 2026-12-22. Nobody tried one for real. A product whose documents are not public is "another product".

use serde_json::{Value, json};

struct Product {
    id: &'static str,
    name: &'static str,
    steps: &'static [&'static str],
    /// Its own page on it.
    guide: Option<&'static str>,
    /// What it fills in with the person's address, where its documents say so.
    person: Option<&'static str>,
}

const PRODUCTS: &[Product] = &[
    Product {
        id: "jamf",
        name: "Jamf Pro",
        steps: &[
            "Open Computers, then Configuration Profiles, and click Upload.",
            "Choose the file. Under General, keep the level at Computer Level.",
            "Under Scope, pick one Mac to try it on, and save.",
        ],
        guide: Some(
            "https://learn.jamf.com/r/en-US/jamf-pro-documentation-current/Uploading_a_Configuration_Profile_macOS",
        ),
        person: Some("$EMAIL"),
    },
    Product {
        id: "intune",
        name: "Microsoft Intune",
        steps: &[
            "Open Devices, Configuration, Create, New policy. Pick macOS, Templates, Custom.",
            "As the deployment channel pick Device, which cannot be changed later. Choose the file.",
            "Assign it to a group with one Mac to try it on, and create it.",
        ],
        guide: Some(
            "https://learn.microsoft.com/en-us/intune/device-configuration/templates/configure-custom-settings-apple?pivots=macos",
        ),
        person: Some("{{mail}}"),
    },
    Product {
        id: "iru",
        name: "Iru (Kandji)",
        steps: &[
            "Open Library, click Add Library Item, and pick Custom Profile.",
            "Set Install on to Mac, and upload the file.",
            "Assign it to a Blueprint with one Mac to try it on, and save.",
        ],
        guide: Some(
            "https://docs.iru.com/en/endpoint/library/library-items-profiles/custom-profiles-overview",
        ),
        person: Some("$EMAIL"),
    },
    Product {
        id: "fleet",
        name: "Fleet",
        steps: &[
            "Open Controls, OS settings, Configuration profiles.",
            "Click Add profile, and upload the file.",
            "Target one Mac to try it on.",
        ],
        guide: Some("https://fleetdm.com/guides/custom-os-settings"),
        person: Some("$FLEET_VAR_HOST_END_USER_IDP_USERNAME"),
    },
    Product {
        id: "jumpcloud",
        name: "JumpCloud",
        steps: &[
            "Open Device Management, Policy Management, and click Add New.",
            "Under macOS pick MDM Custom Configuration Profile, and upload the file.",
            "Bind it to one Mac to try it on, and save.",
        ],
        guide: Some(
            "https://jumpcloud.com/support/create-mac-or-ios-mdm-custom-configuration-profile-policy",
        ),
        person: None,
    },
    Product {
        id: "other",
        name: "Another product",
        steps: &[
            "Find where it takes a custom configuration profile for macOS, and upload the file.",
            "If it asks, install it for the device, not for the user.",
            "Give it to one Mac to try it on.",
        ],
        guide: None,
        person: None,
    },
];

/// Whoever sets it up may not know which one it is; the person the message goes to does.
pub(super) const UNKNOWN: &str = "unknown";

fn known(id: Option<&str>) -> Option<&'static Product> {
    PRODUCTS.iter().find(|product| Some(product.id) == id)
}

/// The variable of product `id` for who uses the Mac.
pub(super) fn person(id: Option<&str>) -> Option<&'static str> {
    known(id)?.person
}

/// Its name and its steps; those of any other for one nobody knows.
pub(super) fn steps(id: Option<&str>) -> (Option<&'static str>, &'static [&'static str]) {
    let named = known(id).filter(|product| product.id != "other");
    let steps = named
        .or_else(|| known(Some("other")))
        .map_or(&[][..], |p| p.steps);
    (named.map(|product| product.name), steps)
}

/// `id` as one of them, or the ids there are.
pub(super) fn named(id: &str) -> Result<&'static str, String> {
    if id == UNKNOWN {
        return Ok(UNKNOWN);
    }
    let ids: Vec<&str> = PRODUCTS.iter().map(|product| product.id).collect();
    known(Some(id))
        .map(|product| product.id)
        .ok_or_else(|| format!("--for is one of {}", ids.join(", ")))
}

pub(super) fn all() -> Value {
    let row = |p: &Product| {
        json!({"id": p.id, "name": p.name, "steps": p.steps, "guide": p.guide,
            "namesPeople": p.person.is_some()})
    };
    PRODUCTS.iter().map(row).collect()
}
