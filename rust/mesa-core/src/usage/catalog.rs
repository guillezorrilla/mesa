//! The public price list. Only the three providers' token rates enter the profile cache.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::profile::managed::{WEB, rules};
use crate::shared::{net::http, state};

const URL: &str = "https://models.dev/api.json";
const DAY: i64 = 86_400_000;

#[derive(Default, Deserialize, Serialize)]
pub(crate) struct Catalog {
    next_check: i64,
    pub(super) prices: BTreeMap<String, Price>,
}

#[derive(Deserialize, Serialize, Debug)]
pub(super) struct Price {
    pub standard: Rate,
    pub tiers: Vec<(u64, Rate)>,
    pub anthropic: bool,
}

#[derive(Deserialize, Serialize, Debug)]
pub(super) struct Rate {
    pub input: f64,
    pub output: f64,
    pub cache_read: Option<f64>,
    pub cache_write: Option<f64>,
}

impl Rate {
    fn valid(&self) -> bool {
        let valid = |n: f64| (0.0..=1_000_000.0).contains(&n);
        valid(self.input)
            && valid(self.output)
            && (self.input > 0.0 || self.output > 0.0)
            && self.cache_read.is_none_or(valid)
            && self.cache_write.is_none_or(valid)
    }
}

impl Price {
    fn parse(cost: &Value, anthropic: bool) -> Option<Self> {
        let standard = Rate::deserialize(cost).ok()?;
        let mut tiers = Vec::new();
        if let Some(entries) = cost.get("tiers") {
            for entry in entries.as_array()? {
                let tier = &entry["tier"];
                if tier["type"] != "context" {
                    return None;
                }
                let above = tier["size"].as_u64()?;
                tiers.push((above, Rate::deserialize(entry).ok()?));
            }
        } else if let Some(long) = cost.get("context_over_200k") {
            tiers.push((200_000, Rate::deserialize(long).ok()?));
        }
        tiers.sort_by_key(|(above, _)| *above);
        let price = Self {
            standard,
            tiers,
            anthropic,
        };
        price.valid().then_some(price)
    }

    pub(super) fn rate(&self, size: f64) -> &Rate {
        self.tiers
            .iter()
            .rev()
            .find(|(above, _)| size > *above as f64)
            .map_or(&self.standard, |(_, rate)| rate)
    }

    fn covers(&self, old: &Self) -> bool {
        // Coverage can change at a boundary in either version of the price list.
        let changes = self
            .tiers
            .iter()
            .chain(&old.tiers)
            .map(|(above, _)| *above as f64 + 1.0);
        std::iter::once(0.0).chain(changes).all(|size| {
            let (new, prior) = (self.rate(size), old.rate(size));
            (prior.cache_read.is_none() || new.cache_read.is_some())
                && (prior.cache_write.is_none() || new.cache_write.is_some())
        })
    }

    fn valid(&self) -> bool {
        self.standard.valid()
            && self
                .tiers
                .iter()
                .all(|(above, rate)| *above > 0 && rate.valid())
    }
}

fn file(root: &Path) -> PathBuf {
    root.join("model-prices.json")
}

pub(crate) fn read(root: &Path) -> Catalog {
    let bytes = std::fs::read(file(root)).unwrap_or_default();
    serde_json::from_slice::<Catalog>(&bytes)
        .ok()
        .filter(|cache| cache.prices.values().all(Price::valid))
        .unwrap_or_default()
}

pub(crate) fn url() -> Option<&'static str> {
    (!rules::off("update.check") && rules::source(WEB).is_ok()).then_some(URL)
}

/// Skip the rest of the catalog while decoding it, including reseller prices for the same ids.
#[derive(Deserialize)]
struct Providers {
    anthropic: Provider,
    openai: Provider,
    google: Provider,
}

#[derive(Deserialize)]
struct Provider {
    models: BTreeMap<String, Model>,
}

#[derive(Deserialize)]
struct Model {
    #[serde(default)]
    cost: Value,
}

fn fetch(url: &str) -> Option<BTreeMap<String, Price>> {
    let response = http::binary("GET", url, &[], None, 24 * 1024 * 1024, 5)?;
    if response.status != 200 {
        return None;
    }
    let providers: Providers = serde_json::from_slice(&response.body).ok()?;
    let mut prices = BTreeMap::new();
    for (provider, anthropic) in [
        (providers.anthropic, true),
        (providers.openai, false),
        (providers.google, false),
    ] {
        let before = prices.len();
        // Newest snapshot first, then the undated id takes precedence.
        for (id, model) in provider.models.into_iter().rev() {
            if id.is_empty()
                || id.len() > 160
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
            {
                continue;
            }
            if let Some(price) = Price::parse(&model.cost, anthropic) {
                let alias = super::pricing::alias(&id);
                if alias == id || !prices.contains_key(&alias) {
                    prices.insert(alias, price);
                }
            }
        }
        if prices.len() == before {
            return None;
        }
    }
    Some(prices)
}

/// Use the last good rates while another report downloads the catalog.
pub(super) fn current(root: &Path) -> Catalog {
    let cache = read(root);
    let now = state::now_ms();
    let fresh = |cache: &Catalog| (1..=DAY).contains(&cache.next_check.saturating_sub(now));
    if fresh(&cache) {
        return cache;
    }
    let path = file(root);
    let Some(Ok(_lock)) = state::Lock::wait(&path.with_extension("lock"), 0, 0) else {
        return cache;
    };
    let mut cache = read(root);
    if !fresh(&cache)
        && let Some(url) = url()
    {
        if let Some(prices) = fetch(url) {
            for (id, price) in prices {
                if cache.prices.get(&id).is_none_or(|old| price.covers(old)) {
                    cache.prices.insert(id, price);
                }
            }
            cache.next_check = now + DAY;
        } else {
            cache.next_check = now + 3_600_000;
        }
        if let Ok(bytes) = serde_json::to_vec(&cache) {
            let _ = state::write_atomic(&path, &bytes, 0o600);
        }
    }
    cache
}
