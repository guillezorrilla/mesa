//! Local recall can match a second word by meaning when a passage already
//! shares one exact term. Never send a vault passage to the embedding provider.
use crate::vault::reading::search;

#[cfg(target_os = "macos")]
pub(super) fn neighbors(words: &[String]) -> Vec<(String, String)> {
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
pub(super) fn neighbors(_: &[String]) -> Vec<(String, String)> {
    Vec::new()
}

pub(super) fn passage(
    body: &str,
    words: &[String],
    pairs: &[(String, String)],
) -> Option<(search::Passage, String)> {
    let mut expanded = words.to_vec();
    expanded.extend(pairs.iter().map(|(_, other)| other.clone()));
    let mut hit = search::passage(body, "", &expanded)?;
    let (asked, found) = pairs.iter().find(|(asked, found)| {
        hit.shared.contains(found) && hit.shared.iter().any(|w| w != asked && words.contains(w))
    })?;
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
        let (hit, why) = find("Invoice approval").unwrap();
        assert_eq!(hit.shared, ["approval"]);
        assert_eq!(why, "billing ~ invoice");
    }
}
