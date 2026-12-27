//! `mesa library propose-note`: a person's own note, or their change to one of the company's, sent for approval.
//! They see the very text that would leave this Mac first, and nothing is written in either vault.

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::company;
use crate::library::notes::content::{self, PREFIX};
use crate::library::people::desk::Desk;
use crate::library::people::staff::Said;
use crate::library::place::Place;
use crate::library::proposals::compare;
use crate::library::proposals::draft::of_item;
use crate::library::proposals::propose::{Outgoing, send};
use crate::library::repo::Repo;
use crate::library::versions::content::File;
use crate::profile::context::person_only;

struct Draft {
    /// Its path in the company's vault.
    to: String,
    /// The text to start a change from.
    text: String,
    out: Outgoing,
}

/// The text of the person's own note at `path`.
fn own(call: &Call, path: &str) -> Result<String, Failure> {
    let config = crate::profile::config::opened(call)?;
    let vault = config["vault"].as_str().unwrap_or_default();
    let unread = || Failure::usage(format!("{path} is no note that Mesa can read"));
    let (refused, at) = crate::vault::scope::out_of_scope(vault, path).ok_or_else(unread)?;
    if let Some(why) = refused {
        return Err(Failure::usage(format!("vault path {path} is {why}")));
    }
    let file = std::path::Path::new(vault).join(at);
    if !file.exists() {
        let message = format!("no item at {path} in {vault}");
        return Err(Failure::new("not_found", message));
    }
    let text = std::fs::read_to_string(&file).map_err(|_| unread())?;
    if crate::profile::context::agent().is_some() {
        use crate::vault::reading::{decision, note};
        let fields = note::frontmatter(&text).ok_or_else(unread)?;
        if decision::private_lesson(&file, fields.get(decision::LESSON_SOURCE)) {
            return Err(unread());
        }
    }
    Ok(text)
}

/// A name for the branch and the title: the file's, in plain letters.
fn slug(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let slug = crate::shared::text::slug::truncated(name.trim_end_matches(".md"), 60);
    if slug.is_empty() { "note".into() } else { slug }
}

fn drafted(call: &Call, repo: &Repo, main: &str) -> Result<Draft, Failure> {
    let given = call.arg("note");
    let change = given.strip_prefix(PREFIX);
    let to = match (change, call.values.value("to")) {
        (Some(_), Some(_)) => {
            return Err(Failure::usage(
                "--to is for a note of your own; a change stays where the company has it",
            ));
        }
        (Some(path), None) => path,
        (None, to) => to.map_or(given, |to| to.strip_prefix(PREFIX).unwrap_or(to)),
    };
    let (refused, to) = crate::vault::scope::written(to);
    if let Some(why) = refused {
        return Err(Failure::usage(format!("vault path {PREFIX}{to} is {why}")));
    }
    let item = content::path(&to);
    if content::name(&item).is_none() {
        let message = format!("a company note is a visible Markdown file (.md), not {to}");
        return Err(Failure::usage(message));
    }
    let tree = repo.sure_tree(main).map_err(Failure::internal)?;
    let theirs = of_item(&item, &tree);
    let now = repo
        .files(&theirs)
        .and_then(|files| files.into_iter().next());
    let text = match (call.values.value("text"), change) {
        (Some(text), _) => text.to_owned(),
        (None, None) => own(call, given)?,
        (None, Some(_)) => now.map_or(String::new(), |file| {
            crate::shared::text::untrusted::typeable(&String::from_utf8_lossy(&file.bytes))
        }),
    };
    if change.is_some() && theirs.is_empty() {
        return Err(Failure::new("not_found", format!("no item at {given}")));
    }
    if text.trim().is_empty() {
        return Err(Failure::usage("a note needs a text"));
    }
    let mine = repo.entries(&[File::text(&item, text.clone())]);
    let out = Outgoing {
        name: slug(&to),
        item,
        main: theirs,
        mine: mine.ok_or_else(|| Failure::internal("git could not keep your change"))?,
        sent: None,
        behind: None,
        look: "the same command and --check".into(),
    };
    Ok(Draft { to, text, out })
}

pub fn propose(call: &Call) -> Said {
    let unread = || Failure::internal("your note could not be compared");
    let place = Place::here(call);
    if !call.values.given("check") {
        person_only("Proposing a note to a company library")?;
        crate::library::versions::take::take(call)?;
        let desk = Desk::open(call)?;
        let main = desk.repo.main().ok_or_else(unread)?;
        let draft = drafted(call, &desk.repo, &main)?;
        return send(call, &desk, &draft.out, &main, |_| Ok(()));
    }
    let state = company::in_use(&place)?.ok_or_else(|| {
        Failure::new("not_found", "this profile has not joined a company library")
    })?;
    let repo = crate::library::versions::take::copy(&place)?;
    let main = repo.main().ok_or_else(unread)?;
    let Draft { to, text, out } = drafted(call, &repo, &main)?;
    let id = compare::id(&repo, &out.main, &out.mine).ok_or_else(unread)?;
    let files = compare::shown(&repo, &out.main, &out.mine).map_err(Failure::internal)?;
    let new = out.main.is_empty();
    let there = match new {
        true => "",
        false => "! The company has a note there, and this changes it.\n",
    };
    let said = format!(
        "What would leave this Mac:\n{}\n\n{there}To send exactly this, say the same with --seen {id} --why \"...\" in place of --check.\nWhoever can open the library can read it, for good.",
        compare::words(&files)
    );
    let data = json!({"path": format!("{PREFIX}{to}"), "company": state.name, "new": new,
        "text": text, "files": files, "id": id});
    Ok((data, said))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_branch_is_named_in_plain_letters() {
        assert_eq!(
            super::slug("wiki/Harbour limit (new).md"),
            "harbour-limit-new"
        );
        assert_eq!(super::slug("wiki/潮.md"), "note");
        assert_eq!(super::slug(&format!("{}.md", "ab ".repeat(40))).len(), 59);
    }
}
