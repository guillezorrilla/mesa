//! Which projects a text names. A name counts at the edges of a word, case aside, and the longest one
//! at a place is the one meant: `lantern-cove` names no project `cove`.

use std::collections::{BTreeSet, HashMap};

/// How long what stands at the start of `text` is when it only looks like the end of a word before a
/// name in a log or a JSON text: a colour, an escaped line break, a character of an address.
fn escape(text: &str) -> Option<usize> {
    let hex = |from: usize, to: usize| {
        let digits = text.get(from..to)?;
        digits
            .bytes()
            .all(|b| b.is_ascii_hexdigit())
            .then_some(digits)
    };
    let (len, code) = match text.as_bytes() {
        [0x1b, ..] => (1, "001b"),
        [b'%', ..] => return hex(1, 3).map(|_| 3),
        [b'\\', b'n' | b'r' | b't' | b'b' | b'f', ..] => return Some(2),
        [b'\\', b'u', ..] => (6, hex(2, 6)?),
        _ => return None,
    };
    let colour = text[len..].strip_prefix('[');
    match colour.filter(|_| code.eq_ignore_ascii_case("001b")) {
        Some(rest) => {
            let end = rest.find(|c| ('@'..='~').contains(&c));
            Some(end.map_or(text.len(), |end| len + 1 + end + 1))
        }
        None => Some(len),
    }
}

/// `text` with a space for each escape; none when it has none.
fn plain(text: &str) -> Option<String> {
    let mut out = String::new();
    let (mut from, mut at) = (0, 0);
    while let Some(next) = text[at..].find(['\x1b', '\\', '%']) {
        at += next;
        match escape(&text[at..]) {
            Some(len) => {
                out.push_str(&text[from..at]);
                out.push(' ');
                at += len;
                from = at;
            }
            None => at += 1,
        }
    }
    (from > 0).then(|| out + &text[from..])
}

/// Names, each of a project that moves or of another one.
pub(super) struct Names {
    /// By the first letter, the longest first: the name in lowercase, and the other project's.
    known: HashMap<char, Vec<(String, Option<String>)>>,
}

/// What a text names.
#[derive(Default)]
pub(super) struct Named {
    /// A project that moves.
    pub ours: bool,
    /// Projects that do not.
    pub others: BTreeSet<String>,
}

impl Names {
    /// `ours` are the names of the projects that move; `others` a name and the project it is of.
    pub fn new(ours: &BTreeSet<String>, others: &[(String, String)]) -> Names {
        let mut known: HashMap<char, Vec<(String, Option<String>)>> = HashMap::new();
        let ours: BTreeSet<String> = ours.iter().map(|n| n.to_lowercase()).collect();
        let others = others
            .iter()
            .map(|(name, of)| (name.to_lowercase(), Some(of.clone())))
            .filter(|(name, _)| !ours.contains(name));
        for (name, of) in ours.iter().map(|n| (n.clone(), None)).chain(others) {
            if let Some(first) = name.chars().next() {
                known.entry(first).or_default().push((name, of));
            }
        }
        for names in known.values_mut() {
            names.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.cmp(b)));
        }
        Names { known }
    }

    pub fn named(&self, text: &str) -> Named {
        let mut found = Named::default();
        self.look(&text.to_lowercase(), &mut found);
        if let Some(plain) = plain(text) {
            self.look(&plain.to_lowercase(), &mut found);
        }
        found
    }

    fn look(&self, text: &str, found: &mut Named) {
        let mut before = ' ';
        let mut skip = 0;
        for (at, c) in text.char_indices() {
            let start = !before.is_alphanumeric() || !c.is_alphanumeric();
            before = c;
            if at < skip || !start {
                continue;
            }
            let rest = &text[at..];
            let whole = |name: &str| {
                rest.strip_prefix(name)
                    .is_some_and(|after| !after.starts_with(char::is_alphanumeric))
            };
            let names = self.known.get(&c).map(Vec::as_slice).unwrap_or_default();
            if let Some((name, of)) = names.iter().find(|(name, _)| whole(name)) {
                skip = at + name.len();
                match of {
                    Some(of) => _ = found.others.insert(of.clone()),
                    None => found.ours = true,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_a_whole_word_and_the_longest_there() {
        let of = |n: &str| (n.to_owned(), n.to_owned());
        let names = Names::new(
            &["lantern-cove".to_owned()].into(),
            &[
                of("cove"),
                of("quiet-harbor"),
                of("harbor"),
                of("Quiet Harbor"),
            ],
        );
        let others = |text: &str| -> Vec<String> { names.named(text).others.into_iter().collect() };
        assert!(names.named("see Lantern-Cove.").ours);
        assert!(others("lantern-cove").is_empty());
        assert!(others("coves and alcove").is_empty());
        assert_eq!(others("~/code/quiet-harbor/src"), ["quiet-harbor"]);
        assert_eq!(others("quiet-harbors harbor-side"), ["harbor"]);
        assert_eq!(others("the QUIET HARBOR app"), ["Quiet Harbor"]);
        // After an escaped line break, a colour and an address's slash. A backslash may also be only that,
        // so both readings count: one name too many asks, one too few would leak.
        assert_eq!(others(r"done\nquiet-harbor"), ["harbor", "quiet-harbor"]);
        assert_eq!(others(r"C:\nquiet\cove"), ["cove"]);
        assert_eq!(others("\x1b[31mcove"), ["cove"]);
        assert_eq!(others(&format!(r"{}u001b[1mcove", '\\')), ["cove"]);
        assert_eq!(others("x%2Fcove"), ["cove"]);
    }
}
