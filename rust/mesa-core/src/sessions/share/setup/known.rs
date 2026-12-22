//! What Settings and `mesa share store show` say of the bucket that is set.

use serde_json::{Value, json};

use super::places;
use super::provider::Provider;
use super::refused::page;
use crate::sessions::share::bucket::Bucket;

/// What is known of the bucket that is set, for Settings: none of it is secret.
pub(in crate::sessions::share) fn set_up(config: &Value) -> Option<Value> {
    let value = &config["sharing"]["bucket"];
    let provider = Provider::of(&Bucket::of(value)?);
    let made = &value["made"];
    let place = made["place"]
        .as_str()
        .or_else(|| value["region"].as_str().filter(|r| *r != "auto"));
    let named = provider
        .zip(place)
        .map(|(provider, place)| places::name(provider, place));
    Some(
        json!({"provider": provider.map(Provider::id), "label": provider.map(Provider::label),
        "place": place, "placeName": named, "days": made["days"], "key": made["key"],
        "page": provider.map(|p| page(p, value["bucket"].as_str().unwrap_or_default()))}),
    )
}
