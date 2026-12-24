//! Where a machine can be made: a zone of Google's and its place, as a person knows it.
//! Checked against Google's list of regions and zones on 2026-12-24.

use serde_json::{Value, json};

pub const PLACES: [(&str, &str); 16] = [
    ("us-central1-a", "Iowa"),
    ("us-east4-a", "Virginia"),
    ("us-west1-a", "Oregon"),
    ("northamerica-northeast1-a", "Montreal"),
    ("northamerica-south1-a", "Queretaro"),
    ("southamerica-east1-a", "Sao Paulo"),
    ("europe-west1-b", "Belgium"),
    ("europe-west2-a", "London"),
    ("europe-west3-a", "Frankfurt"),
    ("europe-southwest1-a", "Madrid"),
    ("africa-south1-a", "Johannesburg"),
    ("me-central1-a", "Doha"),
    ("asia-south1-a", "Mumbai"),
    ("asia-southeast1-a", "Singapore"),
    ("asia-northeast1-a", "Tokyo"),
    ("australia-southeast1-a", "Sydney"),
];

pub fn json() -> Value {
    PLACES
        .iter()
        .map(|(zone, name)| json!({"zone": zone, "name": name}))
        .collect()
}
