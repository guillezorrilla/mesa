//! Local recall can match a second word by meaning when a passage already
//! shares one exact term. Never send a vault passage to the embedding provider.
use crate::vault::reading::search;

/// Only the paired spike can try a bounded lookup in an automatic hook.
#[cfg(debug_assertions)]
pub(super) fn trial(words: &[String], provider: &str) -> Vec<(String, String)> {
    use std::time::Duration;
    let words = words.to_vec();
    let provider = provider.to_owned();
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().spawn(move || {
        let pairs = match provider.as_str() {
            "system" => system_neighbors(&words),
            "timeout" => {
                std::thread::sleep(Duration::from_secs(1));
                Vec::new()
            }
            "error" => return,
            pair => fixed(&words, pair),
        };
        let _ = tx.send(pairs);
    });
    rx.recv_timeout(Duration::from_millis(200))
        .unwrap_or_default()
}

pub(super) fn neighbors(words: &[String]) -> Vec<(String, String)> {
    #[cfg(debug_assertions)]
    if std::env::var_os("MESA_TEST_BIN").is_some() {
        return fixed(
            words,
            &std::env::var("MESA_TEST_NEIGHBOR").unwrap_or_default(),
        );
    }
    system_neighbors(words)
}

#[cfg(debug_assertions)]
fn fixed(words: &[String], pair: &str) -> Vec<(String, String)> {
    pair.split_once(' ')
        .filter(|(term, _)| words.iter().any(|w| w == term))
        .map(|(term, near)| (term.to_owned(), near.to_owned()))
        .into_iter()
        .collect()
}

#[cfg(target_os = "macos")]
fn system_neighbors(words: &[String]) -> Vec<(String, String)> {
    use objc2_foundation::NSString;
    use objc2_natural_language::{NLDistanceType, NLEmbedding, NLLanguageEnglish};

    let mut pairs = Vec::new();
    // SAFETY: the framework supplies the immutable language constant. Only
    // valid, retained strings cross these synchronous, non-mutating calls.
    unsafe {
        let Some(model) =
            NLLanguageEnglish.and_then(|lang| NLEmbedding::wordEmbeddingForLanguage(lang))
        else {
            return pairs;
        };
        for word in words
            .iter()
            .filter(|w| w.bytes().all(|c| c.is_ascii_alphabetic()))
            .take(8)
        {
            let Some(near) = model.neighborsForString_maximumCount_maximumDistance_distanceType(
                &NSString::from_str(word),
                4,
                0.97,
                NLDistanceType::Cosine,
            ) else {
                continue;
            };
            for i in 0..near.count() {
                let candidate = near.objectAtIndex(i).to_string();
                if candidate.len() >= 4 && !words.contains(&candidate) {
                    pairs.push((word.clone(), candidate));
                }
            }
        }
    }
    pairs
}

#[cfg(not(target_os = "macos"))]
fn system_neighbors(_: &[String]) -> Vec<(String, String)> {
    Vec::new()
}

pub(super) fn passage(
    body: &str,
    words: &[String],
    pairs: &[(String, String)],
) -> Option<(search::Passage, String)> {
    let mut expanded = words.to_vec();
    expanded.extend(pairs.iter().map(|(_, other)| other.clone()));
    let pair = |shared: &[String]| {
        pairs.iter().find(|(asked, found)| {
            shared.contains(found) && shared.iter().any(|w| w != asked && words.contains(w))
        })
    };
    let mut hit = search::passage_where(body, "", &expanded, |held| pair(held).is_some())?;
    let (asked, found) = pair(&hit.shared)?;
    hit.shared.retain(|w| words.contains(w));
    Some((hit, format!("{asked} ~ {found}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn related_terms_need_a_distinct_exact_anchor() {
        let query = search::content_words("billing approval");
        let pairs = [("billing".into(), "invoice".into())];
        let find = |text| passage(text, &query, &pairs);
        assert!(find("Billing invoice").is_none());
        assert!(find("Invoice\nApproval").is_none());
        let (hit, why) = find("Billing invoice\nInvoice approval").unwrap();
        assert_eq!(hit.line, 2);
        assert_eq!(hit.shared, ["approval"]);
        assert_eq!(why, "billing ~ invoice");
    }
}
