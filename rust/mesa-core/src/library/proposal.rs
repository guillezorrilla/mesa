//! A proposal: one commit whose author signed, with a touch, exactly what it changes, as the name on a
//! commit is only a claim. The last line of its message is `Mesa-Proposal: <account id> <once>
//! <signature>`. It names the difference and not the commit, as a host makes a new commit of it when it
//! merges, and it counts once: what was taken back does not come again by an old signature.

use ring::digest::{SHA256, digest};
use serde_json::json;

use crate::cli::output::Failure;
use crate::library::people::Person;
use crate::library::repo::{Entry, Repo};
use crate::library::signature;

/// What the signature is for, so none for a mark counts here and none for this counts there.
const NAMESPACE: &str = "mesa-proposal";
const LINE: &str = "\nMesa-Proposal: ";

pub struct Proposal {
    /// The account id at the host of who says they wrote it.
    pub by: String,
    /// Their words: a title, and why.
    pub message: String,
    /// The text they signed.
    text: String,
    signature: String,
}

impl Proposal {
    /// The one in `commit`, which follows `parent`, for the library that starts at `start`.
    pub fn read(repo: &Repo, start: &str, parent: &str, commit: &str) -> Result<Proposal, String> {
        let unsigned = "nobody signed what it changes";
        let said = repo.message(commit).ok_or(unsigned)?;
        let (message, line) = said.trim_end().rsplit_once(LINE).ok_or(unsigned)?;
        let [by, once, signature] = line.split(' ').collect::<Vec<_>>()[..] else {
            return Err(unsigned.into());
        };
        let message = message.trim_end();
        let change = (&repo.tree(parent)?[..], &repo.tree(commit)?[..]);
        Ok(Proposal {
            by: by.into(),
            message: message.into(),
            text: text(start, by, once, message, change),
            signature: signature::armored(signature),
        })
    }

    /// The message of the commit by which `by` proposes `change`, signed by `sign`.
    pub fn write(
        start: &str,
        by: &str,
        message: &str,
        change: (&[Entry], &[Entry]),
        sign: impl FnOnce(&str, &str) -> Result<String, Failure>,
    ) -> Result<String, Failure> {
        let once = crate::shared::state::uuid();
        let once = once.ok_or_else(|| Failure::internal("this Mac gave no random number"))?;
        let message = message.trim_end();
        let signed = sign(&text(start, by, &once, message, change), NAMESPACE)?;
        let signature: String = signed.lines().filter(|l| !l.starts_with('-')).collect();
        Ok(format!("{message}\n{LINE}{by} {once} {signature}\n"))
    }

    pub fn signed_by(&self, person: &Person) -> bool {
        let keys: Vec<_> = person.key.iter().cloned().collect();
        signature::signer(&self.signature, self.text.as_bytes(), NAMESPACE, &keys).is_some()
    }

    /// What it is known by once it was approved.
    pub fn id(&self) -> String {
        let hash = digest(&SHA256, self.text.as_bytes());
        hash.as_ref().iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// What a proposer signs: whose library, who, once, their words, and each file taken out and put in.
fn text(
    start: &str,
    by: &str,
    once: &str,
    message: &str,
    (before, after): (&[Entry], &[Entry]),
) -> String {
    let only = |these: &[Entry], those: &[Entry]| {
        let mut only: Vec<&Entry> = these.iter().filter(|e| !those.contains(e)).collect();
        only.sort_by(|a, b| a.path.cmp(&b.path));
        let line = |e: &Entry| json!([e.path, e.mode, e.blob]);
        only.into_iter().map(line).collect::<Vec<_>>()
    };
    let (out, put) = (only(before, after), only(after, before));
    json!([1, start, by, once, message, out, put]).to_string()
}
