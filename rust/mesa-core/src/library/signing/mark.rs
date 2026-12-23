//! A mark: a signed git tag, read the one way git writes it.

use crate::library::people::Person;
use crate::library::signing::signature;

pub struct Mark<'a> {
    pub commit: &'a str,
    pub name: &'a str,
    pub message: &'a str,
    /// When its signer says they made it, in seconds.
    pub at: Option<i64>,
    signed: &'a str,
    signature: &'a str,
}

impl<'a> Mark<'a> {
    /// A tag object's text: `object`, `type commit`, `tag`, `tagger`, its message, and one SSH
    /// signature over all of that at its end.
    pub fn read(text: &'a str) -> Option<Mark<'a>> {
        let at = text.find("-----BEGIN ")?;
        let (signed, signature) = text.split_at(at);
        signed.ends_with('\n').then_some(())?;
        let (head, message) = signed.split_once("\n\n")?;
        let mut lines = head.split('\n');
        let commit = lines.next()?.strip_prefix("object ")?;
        (lines.next()? == "type commit").then_some(())?;
        let name = lines.next()?.strip_prefix("tag ")?;
        let tagger = lines.next()?.strip_prefix("tagger ")?;
        let at = tagger.rsplit(' ').nth(1).and_then(|at| at.parse().ok());
        lines.next().is_none().then_some(Mark {
            commit,
            name,
            message,
            at,
            signed,
            signature,
        })
    }

    /// Who of `people` signed it, with a touch of their key.
    pub fn signer<'p>(&self, people: &'p [Person]) -> Option<&'p Person> {
        let keyed = |p: &'p Person| Some((p, p.key.clone()?));
        let (keyed, keys): (Vec<&Person>, Vec<_>) = people.iter().filter_map(keyed).unzip();
        let by = signature::signer(self.signature, self.signed.as_bytes(), "git", &keys)?;
        Some(keyed[by])
    }
}
