//! A reading costs the profile's price, then the public catalog's, then the offline list's.

use std::cell::RefCell;
use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::shared::hash::sha256;
use crate::usage::{catalog, ledger::Tokens};

/// A model's rates in USD per million tokens (`Price`).
#[derive(Clone, Debug)]
struct Rates<'a> {
    input: f64,
    output: f64,
    cache_read: f64,
    cache_write: Option<f64>,
    as_of: &'a str,
    anthropic: bool,
    /// Above a prompt size, the multipliers of input and output.
    long: Option<(f64, f64, f64)>,
}

const fn anthropic(
    input: f64,
    output: f64,
    cache_read: f64,
    as_of: &'static str,
) -> Rates<'static> {
    Rates {
        input,
        output,
        cache_read,
        cache_write: None,
        as_of,
        anthropic: true,
        long: None,
    }
}

/// PRICES.
fn listed(alias: &str) -> Option<Rates<'static>> {
    Some(match alias {
        "claude-fable-5-2" | "claude-mythos-5-2" => anthropic(8.0, 40.0, 0.2, "2026-11-03"),
        "claude-fable-5-1" | "claude-mythos-5-1" => anthropic(10.0, 50.0, 0.25, "2026-09-25"),
        "claude-fable-5" => anthropic(10.0, 50.0, 1.0, "2026-09-25"),
        "claude-opus-5-6" | "claude-opus-5-5" => anthropic(4.0, 20.0, 0.2, "2026-12-21"),
        "claude-opus-5" | "claude-opus-4-8" | "claude-opus-4-7" | "claude-opus-4-6" => {
            anthropic(5.0, 25.0, 0.5, "2026-09-25")
        }
        "claude-sonnet-5-6" => anthropic(2.0, 10.0, 0.1, "2026-12-21"),
        "claude-sonnet-5-5" | "claude-sonnet-5" => anthropic(2.0, 10.0, 0.2, "2026-09-25"),
        "claude-sonnet-4-6" => anthropic(3.0, 15.0, 0.3, "2026-09-25"),
        "claude-haiku-5-5" => Rates {
            long: Some((100_000.0, 5.0, 5.0)),
            ..anthropic(0.1, 0.5, 0.01, "2026-10-06")
        },
        "claude-haiku-4-5" => anthropic(1.0, 5.0, 0.1, "2026-09-25"),
        "gpt-6.3-astra" => Rates {
            input: 8.0,
            output: 40.0,
            cache_read: 0.4,
            cache_write: Some(10.0),
            as_of: "2026-12-26",
            anthropic: false,
            long: Some((272_000.0, 2.0, 1.5)),
        },
        "gpt-6-astra" => Rates {
            input: 10.0,
            output: 50.0,
            cache_read: 1.0,
            cache_write: Some(12.5),
            as_of: "2026-12-10",
            anthropic: false,
            long: Some((272_000.0, 2.0, 1.5)),
        },
        _ => return None,
    })
}

/// `priceAlias`: lowercase, no provider prefix, no dated snapshot.
pub fn alias(model: &str) -> String {
    use crate::shared::text::js_regex::JsRegex;
    use std::sync::LazyLock;
    static PATTERNS: LazyLock<[JsRegex; 3]> = LazyLock::new(|| {
        [
            r"^.*\/",
            r"^(?:[a-z]+\.)?anthropic\.",
            r"(?:[-@]\d{8}|-\d{4}-\d{2}-\d{2})?(?:-v\d+:\d+)?$",
        ]
        .map(|source| JsRegex::new(source, "g"))
    });
    // Each matches at most once but for an empty match after it, so `g` replaces as `replace` does.
    let name = PATTERNS.iter().fold(model.to_lowercase(), |s, re| {
        re.replace_all(&s, |_| String::new())
    });
    if name.starts_with("gemini-") {
        return crate::agents::antigravity::lines::model_and_effort(&name)
            .0
            .to_owned();
    }
    name
}

/// The profile's `usage.prices` by alias, later entries winning; `None` when one is unsure.
pub struct Pricing {
    custom: Vec<(String, Rates<'static>)>,
    catalog: catalog::Catalog,
    revision: String,
    /// Each model's alias once worked out: a ledger prices the same few models over and over.
    aliases: RefCell<HashMap<String, String>>,
}

impl Pricing {
    pub(crate) fn new(
        catalog: catalog::Catalog,
        overrides: Option<&Map<String, Value>>,
    ) -> Option<Pricing> {
        let mut custom: Vec<(String, Rates)> = Vec::new();
        for (model, rates) in overrides.into_iter().flatten() {
            let rate = |k: &str| rates.get(k).and_then(Value::as_f64);
            let rates = Rates {
                input: rate("input")?,
                output: rate("output")?,
                cache_read: rate("cacheRead")?,
                cache_write: match rates.get("cacheWrite") {
                    None => None,
                    Some(v) => Some(v.as_f64()?),
                },
                as_of: "config",
                anthropic: false,
                long: None,
            };
            let alias = alias(model);
            match custom.iter_mut().find(|(a, _)| *a == alias) {
                Some(slot) => slot.1 = rates,
                None => custom.push((alias, rates)),
            }
        }
        let revision = sha256(&serde_json::to_vec(&catalog.prices).ok()?);
        Some(Pricing {
            catalog,
            revision: format!("models.dev-{}", &revision[..16]),
            custom,
            aliases: RefCell::default(),
        })
    }

    /// Invalidate the status line tally when rates change, even within a release.
    pub fn version(&self) -> String {
        let effective = format!(
            "{}{}{:?}",
            crate::cli::table::table().version,
            self.revision,
            self.custom
        );
        sha256(effective.as_bytes())[..16].to_owned()
    }

    /// A reading's priceVersion and estimatedCostUsd, each unknown where its price is.
    pub fn price(
        &self,
        model: Option<&str>,
        tier: Option<&str>,
        tokens: &Tokens,
    ) -> (Option<String>, Option<f64>) {
        let unknown = (None, None);
        let all = [
            tokens.input,
            tokens.output,
            tokens.cache_read,
            tokens.cache_write,
            tokens.cache_write_5m,
            tokens.cache_write_1h,
        ];
        if all.iter().all(|n| *n == Some(0)) {
            return (None, Some(0.0));
        }
        let Some(model) = model else {
            return unknown;
        };
        let known = self.aliases.borrow().get(model).cloned();
        let alias = known.unwrap_or_else(|| {
            let alias = alias(model);
            let mut aliases = self.aliases.borrow_mut();
            aliases.insert(model.to_owned(), alias.clone());
            alias
        });
        if alias.is_empty() {
            return unknown;
        }
        let own = self
            .custom
            .iter()
            .find(|(a, _)| *a == alias)
            .map(|(_, r)| r.clone());
        let times = match tier {
            None => 1.0,
            Some("fast") => 2.0,
            Some(_) => return unknown,
        };
        let [
            Some(input),
            Some(output),
            Some(cache_read),
            Some(cache_write),
            five,
            hour,
        ] = all.map(|n| n.map(|n| n as f64))
        else {
            return unknown;
        };
        let size = input + cache_read + cache_write;
        let rates = if let Some(own) = own {
            own
        } else if let Some(price) = self.catalog.prices.get(&alias) {
            let rate = price
                .tiers
                .iter()
                .rev()
                .find(|(above, _)| size > *above as f64)
                .map_or(&price.standard, |(_, rate)| rate);
            if (cache_read > 0.0 && rate.cache_read.is_none())
                || (cache_write > 0.0 && rate.cache_write.is_none())
            {
                return unknown;
            }
            Rates {
                input: rate.input,
                output: rate.output,
                cache_read: rate.cache_read.unwrap_or_default(),
                cache_write: rate.cache_write,
                as_of: &self.revision,
                anthropic: price.anthropic,
                long: None,
            }
        } else if let Some(offline) = listed(&alias) {
            offline
        } else {
            return unknown;
        };
        let write = rates.cache_write.unwrap_or(rates.input * 1.25);
        let writes = match (five, hour) {
            (Some(five), Some(hour)) => {
                if five + hour != cache_write {
                    return unknown;
                }
                five * write + hour * rates.input * 2.0
            }
            _ if rates.anthropic && cache_write > 0.0 => return unknown,
            _ => cache_write * write,
        };
        let long = rates.long.filter(|(above, _, _)| size > *above);
        let prompt = input * rates.input + cache_read * rates.cache_read + writes;
        let (long_in, long_out) = long.map_or((1.0, 1.0), |(_, i, o)| (i, o));
        let cost = (times * (long_in * prompt + long_out * output * rates.output)) / 1_000_000.0;
        let version = format!("{alias}:{}:{}-api", rates.as_of, tier.unwrap_or("standard"));
        (Some(version), Some(cost))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_as_core_strips_them() {
        let a = alias;
        assert_eq!(a("claude-opus-4-6-20251001"), "claude-opus-4-6");
        assert_eq!(
            a("us.anthropic.claude-haiku-4-5@20251001"),
            "claude-haiku-4-5"
        );
        assert_eq!(a("openai/GPT-6-Astra-2026-10-01"), "gpt-6-astra");
        assert_eq!(a("anthropic.claude-sonnet-4-6-v1:0"), "claude-sonnet-4-6");
        assert_eq!(a("x-12345678-v2:3"), "x");
        assert_eq!(a("model-1234567"), "model-1234567");
        assert_eq!(a("A/b\nC/\u{130}-20251001"), "b\nc/i\u{307}");
    }

    /// `ALIAS_TWIN=<cases.jsonl>`, each `[model, priceAlias(model)]` from core.
    #[test]
    #[ignore]
    fn alias_twin_against_core() {
        let path = std::env::var("ALIAS_TWIN").unwrap();
        let (mut ok, mut bad) = (0, Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let (model, expect): (String, String) = serde_json::from_str(line).unwrap();
            if alias(&model) == expect {
                ok += 1;
            } else {
                bad.push(format!(
                    "{model:?}: core {expect:?} rust {:?}",
                    alias(&model)
                ));
            }
        }
        eprintln!("{}", serde_json::json!({"ok": ok, "bad": bad.len()}));
        assert!(bad.is_empty(), "{:#?}", &bad[..bad.len().min(20)]);
    }
}
