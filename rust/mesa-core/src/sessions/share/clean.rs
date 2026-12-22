//! What leaves in a share, redacted: key values, key shapes and other shares' keys as `***`, the home folder as `~`, and
//! how many keys went.

use std::cell::Cell;

use crate::shared::js_regex::JsRegex;
use crate::shared::redact::{REDACTED, whole};

/// The start of a key at the end of a text that was cut, too short for the Guardrail's shapes.
const CUT_KEY: &str = r"(?:\b(?:sk-|gh[pousr]_|github_pat_|AKIA|ASIA|xox[a-eprs]|xapp-|[rs]k_live_|AIza)[\w%+/=-]*|-----BEGIN [A-Z0-9 -]*)$";

pub(super) struct Cleaner {
    home: String,
    secrets: Vec<String>,
    cut_key: JsRegex,
    replaced: Cell<usize>,
}

impl Cleaner {
    pub(super) fn new(home: String, secrets: Vec<String>) -> Cleaner {
        Cleaner {
            home,
            secrets,
            cut_key: JsRegex::new(CUT_KEY, ""),
            replaced: Cell::new(0),
        }
    }

    /// The same rules, counting from none.
    pub(super) fn again(self) -> Cleaner {
        self.replaced.set(0);
        self
    }

    /// How many keys were replaced so far.
    pub(super) fn replaced(&self) -> usize {
        self.replaced.get()
    }

    pub(super) fn text(&self, text: &str) -> String {
        let clean = whole(text, &self.home, &self.secrets);
        let clean = crate::decisions::guardrail_patterns::without_secrets(&clean, REDACTED);
        let clean = super::link::hidden(&clean);
        self.count(text, clean)
    }

    /// `text` for one Mesa may have cut, with `...` after it or not: a key the cut went through is
    /// not whole, so its start goes too.
    pub(super) fn cut(&self, text: &str) -> String {
        let clean = self.text(text);
        let (body, dots) = match clean.strip_suffix("...") {
            Some(body) => (body, "..."),
            None => (clean.as_str(), ""),
        };
        let body = self.cut_key.replace_first(body, |_| REDACTED.to_owned());
        let held = self.secrets.iter().filter(|s| s.len() >= 4).find_map(|s| {
            let starts = s.char_indices().map(|(at, _)| at).filter(|at| *at >= 4);
            starts.rev().find(|at| body.ends_with(&s[..*at]))
        });
        let body = match held {
            Some(n) => format!("{}{REDACTED}", &body[..body.len() - n]),
            None => body,
        };
        self.count(&clean, format!("{body}{dots}"))
    }

    fn count(&self, before: &str, after: String) -> String {
        let marks = |t: &str| t.matches(REDACTED).count();
        let new = marks(&after).saturating_sub(marks(before));
        self.replaced.set(self.replaced.get() + new);
        after
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_whole_or_cut_are_replaced_and_counted() {
        let c = Cleaner::new("/Users/tide".into(), vec!["lanternsecret".into()]);
        let key = format!("ghp_{}", "a1".repeat(18));
        assert_eq!(
            c.text(&format!("{key} lanternsecret /Users/tide/cove")),
            "*** *** ~/cove"
        );
        assert_eq!(c.replaced(), 2);
        assert_eq!(c.cut("Bash echo ghp_a1a1a1..."), "Bash echo ***...");
        assert_eq!(c.cut("Bash echo lanternse..."), "Bash echo ***...");
        assert_eq!(c.cut("Bash echo tides..."), "Bash echo tides...");
        assert_eq!(c.replaced(), 4);
    }
}
