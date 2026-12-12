//! usage/pricing.ts `listPricing`: a reading's estimated cost from the built-in list prices, the
//! profile's `usage.prices` winning, with the same arithmetic in the same order so the doubles agree.

use serde_json::{Map, Value};

/// A model's rates in USD per million tokens (`Price`).
#[derive(Clone)]
struct Rates {
    input: f64,
    output: f64,
    cache_read: f64,
    cache_write: Option<f64>,
    as_of: &'static str,
    anthropic: bool,
    /// Above a prompt size, the multipliers of input and output.
    long: Option<(f64, f64, f64)>,
}

const fn anthropic(input: f64, output: f64, cache_read: f64, as_of: &'static str) -> Rates {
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
fn listed(alias: &str) -> Option<Rates> {
    Some(match alias {
        "claude-fable-5-2" | "claude-mythos-5-2" => anthropic(8.0, 40.0, 0.2, "2026-11-03"),
        "claude-fable-5-1" | "claude-mythos-5-1" => anthropic(10.0, 50.0, 0.25, "2026-09-25"),
        "claude-fable-5" => anthropic(10.0, 50.0, 1.0, "2026-09-25"),
        "claude-opus-5-5" => anthropic(4.0, 20.0, 0.2, "2026-09-28"),
        "claude-opus-5" | "claude-opus-4-8" | "claude-opus-4-7" | "claude-opus-4-6" => {
            anthropic(5.0, 25.0, 0.5, "2026-09-25")
        }
        "claude-sonnet-5-5" | "claude-sonnet-5" => anthropic(2.0, 10.0, 0.2, "2026-09-25"),
        "claude-sonnet-4-6" => anthropic(3.0, 15.0, 0.3, "2026-09-25"),
        "claude-haiku-5-5" => Rates {
            long: Some((100_000.0, 5.0, 5.0)),
            ..anthropic(0.1, 0.5, 0.01, "2026-10-06")
        },
        "claude-haiku-4-5" => anthropic(1.0, 5.0, 0.1, "2026-09-25"),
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

/// `priceAlias`: lowercase, no provider prefix, no dated snapshot. `None` for a model this does
/// not lowercase as JS does (outside ASCII) or whose regexes a line break would cut.
pub fn alias(model: &str) -> Option<String> {
    if !model.is_ascii() || model.contains(['\n', '\r']) {
        return None;
    }
    let lower = model.to_ascii_lowercase();
    let mut s = lower
        .rsplit_once('/')
        .map_or(lower.as_str(), |(_, rest)| rest);
    // ^(?:[a-z]+\.)?anthropic\.
    if let Some((head, rest)) = s.split_once('.')
        && !head.is_empty()
        && head.bytes().all(|b| b.is_ascii_lowercase())
        && let Some(rest) = rest.strip_prefix("anthropic.")
    {
        s = rest;
    } else if let Some(rest) = s.strip_prefix("anthropic.") {
        s = rest;
    }
    // (?:[-@]\d{8}|-\d{4}-\d{2}-\d{2})?(?:-v\d+:\d+)?$ at the leftmost place it matches to the end.
    let cut = (0..=s.len())
        .find(|&i| snapshot(&s.as_bytes()[i..]))
        .unwrap_or(s.len());
    Some(s[..cut].to_owned())
}

fn snapshot(t: &[u8]) -> bool {
    let digits = |t: &[u8], n: usize| t.len() >= n && t[..n].iter().all(u8::is_ascii_digit);
    let version = |t: &[u8]| -> bool {
        if t.is_empty() {
            return true;
        }
        let Some(rest) = t.strip_prefix(b"-v") else {
            return false;
        };
        let major = rest.iter().take_while(|b| b.is_ascii_digit()).count();
        let rest = &rest[major..];
        let Some(rest) = rest.strip_prefix(b":") else {
            return false;
        };
        major > 0 && !rest.is_empty() && rest.iter().all(u8::is_ascii_digit)
    };
    let dated8 = (t.first() == Some(&b'-') || t.first() == Some(&b'@')) && digits(&t[1..], 8);
    let dated = t.len() >= 11
        && t[0] == b'-'
        && digits(&t[1..], 4)
        && t[5] == b'-'
        && digits(&t[6..], 2)
        && t[8] == b'-'
        && digits(&t[9..], 2);
    (dated8 && version(&t[9..])) || (dated && version(&t[11..])) || version(t)
}

/// The profile's `usage.prices` by alias, later entries winning; `None` when one is unsure.
pub struct Pricing {
    custom: Vec<(String, Rates)>,
}

impl Pricing {
    pub fn new(overrides: Option<&Map<String, Value>>) -> Option<Pricing> {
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
            let alias = alias(model)?;
            match custom.iter_mut().find(|(a, _)| *a == alias) {
                Some(slot) => slot.1 = rates,
                None => custom.push((alias, rates)),
            }
        }
        Some(Pricing { custom })
    }

    /// `price(row)`: its priceVersion and estimatedCostUsd. `None` when unsure.
    pub fn price(&self, row: &Value) -> Option<(Value, Value)> {
        let tokens = row["tokens"].as_object()?;
        let unknown = (Value::Null, Value::Null);
        if tokens.values().all(|v| v.as_f64() == Some(0.0)) {
            return Some((Value::Null, Value::from(0)));
        }
        let Some(model) = row.get("model") else {
            return Some(unknown);
        };
        let alias = alias(model.as_str()?)?;
        if alias.is_empty() {
            return Some(unknown);
        }
        let own = self
            .custom
            .iter()
            .find(|(a, _)| *a == alias)
            .map(|(_, r)| r.clone());
        let tier = match row.get("tier") {
            None => None,
            Some(t) => Some(t.as_str()?),
        };
        let times = match tier {
            None => 1.0,
            Some("fast") => 2.0,
            Some(_) => return Some(unknown),
        };
        let Some(rates) = own.or_else(|| listed(&alias)) else {
            return Some(unknown);
        };
        let t = |k: &str| tokens.get(k).and_then(Value::as_f64);
        let (Some(input), Some(output), Some(cache_read), Some(cache_write)) =
            (t("input"), t("output"), t("cacheRead"), t("cacheWrite"))
        else {
            return Some(unknown);
        };
        let write = rates.cache_write.unwrap_or(rates.input * 1.25);
        let writes = match (t("cacheWrite5m"), t("cacheWrite1h")) {
            (Some(five), Some(hour)) => {
                if five + hour != cache_write {
                    return Some(unknown);
                }
                five * write + hour * rates.input * 2.0
            }
            _ if rates.anthropic && cache_write > 0.0 => return Some(unknown),
            _ => cache_write * write,
        };
        let long = rates
            .long
            .filter(|(above, _, _)| input + cache_read + cache_write > *above);
        let prompt = input * rates.input + cache_read * rates.cache_read + writes;
        let (long_in, long_out) = long.map_or((1.0, 1.0), |(_, i, o)| (i, o));
        let cost = (times * (long_in * prompt + long_out * output * rates.output)) / 1_000_000.0;
        let version = format!("{alias}:{}:{}-api", rates.as_of, tier.unwrap_or("standard"));
        Some((Value::String(version), crate::js_json::number(cost)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_as_core_strips_them() {
        let a = |m: &str| alias(m).unwrap_or_default();
        assert_eq!(a("claude-opus-4-6-20251001"), "claude-opus-4-6");
        assert_eq!(
            a("us.anthropic.claude-haiku-4-5@20251001"),
            "claude-haiku-4-5"
        );
        assert_eq!(a("openai/GPT-6-Astra-2026-10-01"), "gpt-6-astra");
        assert_eq!(a("anthropic.claude-sonnet-4-6-v1:0"), "claude-sonnet-4-6");
        assert_eq!(a("x-12345678-v2:3"), "x");
        assert_eq!(a("model-1234567"), "model-1234567");
    }
}
