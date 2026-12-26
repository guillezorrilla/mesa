//! A proposal as whoever may approve it reads it: who signed it, and the whole difference between what every
//! Mac uses now and what it would use then. What was merged before and waits for a signature is in that
//! difference too, as one signature answers for all of it.

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::library::host::proposals::Pull;
use crate::library::people::Person;
use crate::library::people::desk::{Desk, Standing};
use crate::library::proposals::compare;
use crate::library::proposals::proposal::Proposal;
use crate::library::repo::Entry;
use crate::library::versions::check;
use crate::library::versions::ledger::item;
use crate::shared::text::untrusted::seen;

pub struct Review {
    pub pull: Pull,
    /// The main branch when it was read, and the commit there would be after it: one made here, or
    /// the main branch itself once it is merged.
    pub main: String,
    pub commit: String,
    /// Who signed the proposal, and their words.
    pub author: Person,
    pub title: String,
    pub why: String,
    pub paths: Vec<String>,
    before: Vec<Entry>,
    after: Vec<Entry>,
    /// The changed things that stay as they were taken back.
    stays: Vec<String>,
    /// How many other changes were merged before and wait for the same signature.
    pub earlier: usize,
    /// Why this person may not approve it, or nobody.
    pub refused: Option<String>,
}

impl Review {
    /// The one `pull` carries; the words for one that no Mac would take, whoever approves it.
    pub fn read(desk: &Desk, at: &Standing, pull: Pull) -> Result<Review, String> {
        let repo = &desk.repo;
        let main = repo.main().ok_or("the main branch does not read")?;
        let gone = "it is not at GitHub in the form it was asked for";
        let head = repo.bring(&desk.state.url, pull.number).ok_or(gone)?;
        if head != pull.head {
            return Err(gone.into());
        }
        let commits = repo.commits(None, &head).unwrap_or_default();
        let parent = match commits.first().map(|c| &c.parents[..]) {
            Some([parent]) if repo.in_main(parent) => parent,
            _ => return Err("it is not one change after the main branch".into()),
        };
        let start = &desk.state.start;
        let proposal = Proposal::read(repo, start, parent, &head)?;
        let checks = desk.checks(&at.shipped);
        let author = checks.proposer(&proposal, at.next)?.clone();
        let commit = if pull.merged.is_some() {
            main.clone()
        } else {
            onto_main(desk, (parent, &head), &main)?
        };

        let before = repo.sure_tree(&at.commit)?;
        let after = repo.sure_tree(&commit)?;
        let paths = check::differing(&before, &after);
        let mut touched: Vec<String> = paths.iter().map(|p| item(p).to_owned()).collect();
        touched.dedup();
        let of = |tree: Vec<Entry>| -> Vec<Entry> {
            let mut tree = tree;
            tree.retain(|e| touched.iter().any(|t| t == item(&e.path)));
            tree
        };
        // From what the Macs use, where an older text may be held, and not from what main has.
        let used = of(at.ledger.files(repo, &at.commit)?);
        let me = desk.roster.at(at.next).iter().find(|p| p.id == desk.me.id);
        let judged = match me {
            None => Err("you are not one of the library's people".to_owned()),
            Some(me) => checks.judged(at.last(), &at.ledger, at.next, (&commit, check::YES), me),
        };
        let stays = match &judged {
            Err(_) => Vec::new(),
            Ok((_, ledger)) => {
                let then = ledger.files(repo, &commit)?;
                let same = |name: &&String| {
                    let one = |e: &&Entry| item(&e.path) == *name;
                    then.iter().filter(one).eq(used.iter().filter(one))
                };
                touched.iter().filter(same).cloned().collect()
            }
        };
        let (title, why) = proposal
            .message
            .split_once("\n\n")
            .unwrap_or((&proposal.message, ""));
        Ok(Review {
            title: seen(title),
            why: why.split('\n').map(seen).collect::<Vec<_>>().join("\n"),
            before: used,
            after: of(after),
            earlier: repo
                .commits(Some(&at.commit), &main)
                .unwrap_or_default()
                .len()
                - usize::from(pull.merged.is_some() && main != at.commit),
            refused: judged.err(),
            pull,
            main,
            commit,
            author,
            paths,
            stays,
        })
    }

    pub fn id(&self, desk: &Desk) -> Option<String> {
        compare::id(&desk.repo, &self.before, &self.after)
    }

    pub fn row(&self, desk: &Desk) -> Value {
        json!({
            "number": self.pull.number, "title": self.title, "why": self.why,
            "author": self.author.login, "mine": self.author.id == desk.me.id,
            "confirmed": self.author.unconfirmed.is_empty(),
            "paths": self.paths, "merged": self.pull.merged.is_some(), "stays": self.stays, "earlier": self.earlier,
            "may": self.refused.is_none(), "refused": self.refused,
        })
    }

    /// Its row with the whole difference, and the id by which a person says they read it.
    pub fn whole(&self, desk: &Desk) -> Result<(Value, String), Failure> {
        let files = compare::shown(&desk.repo, &self.before, &self.after);
        let files = files.map_err(Failure::internal)?;
        let id = self.id(desk);
        let id = id.ok_or_else(|| Failure::internal("the change could not be compared"))?;
        let mut data = self.row(desk);
        data["files"] = json!(files);
        data["id"] = json!(id);
        let number = self.pull.number;
        let next = match &self.refused {
            None => format!(
                "To approve exactly this: mesa library approve {number} --seen {id}\nTo send it back: mesa library send-back {number} --why \"...\""
            ),
            Some(why) => format!("You cannot approve it: {why}"),
        };
        let stays = self.stays.iter();
        let stays: String = stays
            .map(|name| format!("\n! {name} stays as it was when it was taken back."))
            .collect();
        let earlier = if self.earlier > 0 {
            "\n! Something merged before it is not signed yet. It is shown here too, and your signature is one for both."
        } else {
            ""
        };
        let text = format!(
            "{}{earlier}\n\n{}{stays}\n\n{next}",
            self.line(),
            compare::words(&files)
        );
        Ok((data, text))
    }

    pub fn line(&self) -> String {
        let waits = if self.author.unconfirmed.is_empty() {
            ""
        } else {
            ", who is not confirmed yet"
        };
        let merged = if self.pull.merged.is_some() {
            " It is merged, and reaches no Mac until someone signs it."
        } else {
            ""
        };
        format!(
            "{}  {}, from {}{waits}: \"{}\"{merged}",
            self.pull.number,
            self.title,
            self.author.login,
            self.why.replace('\n', " ")
        )
    }
}

/// The change of `head` after `parent`, made one after `main` as the host will make it: only when nobody
/// changed the same files since.
fn onto_main(desk: &Desk, (parent, head): (&str, &str), main: &str) -> Result<String, String> {
    let repo = &desk.repo;
    let (old, new) = (repo.sure_tree(parent)?, repo.sure_tree(head)?);
    let mut tree = repo.sure_tree(main)?;
    let paths = check::differing(&old, &new);
    if check::differing(&old, &tree)
        .iter()
        .any(|p| paths.contains(p))
    {
        return Err(
            "the same text changed since it was sent; its author has to send it again".into(),
        );
    }
    tree.retain(|e| !paths.contains(&e.path));
    tree.extend(new.into_iter().filter(|e| paths.contains(&e.path)));
    let unwritten = || "git could not write it".to_owned();
    let message = repo.message(head).ok_or_else(unwritten)?;
    let made = repo
        .tree_of(&tree)
        .and_then(|tree| repo.commit(&tree, Some(main), &message, &desk.me));
    made.ok_or_else(unwritten)
}
