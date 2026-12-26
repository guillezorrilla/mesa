//! Who approved what was merged at Bitbucket, read from its log of the pull request, as an approval there
//! names no commit. People trust such a name, so whatever the log leaves open names nobody.

use serde_json::Value;

use crate::library::host::clean;

/// The most events of one pull request that are read.
pub(super) const EVENTS: usize = 50;

/// A moment of Bitbucket's own clock, to the second; none for one written in another way.
fn moment(at: &Value) -> Option<&str> {
    let at = at.as_str()?;
    (at.ends_with("+00:00") || at.ends_with('Z')).then(|| at.get(..19))?
}

/// Who `person` is. Every answer has this id; the account's, which `prs::reach::fields::user` takes first, is
/// missing in some, and one person with two ids could approve their own change.
pub(super) fn uuid(person: &Value) -> Option<&str> {
    person["uuid"].as_str()
}

/// How long the text that was merged stood before it was, and who ever brought it.
struct Stood<'a> {
    since: &'a str,
    until: &'a str,
    pushers: Vec<&'a str>,
}

/// None when the log of `pull` leaves any of it open. The pull request itself does not say when it was
/// merged: the first of its updates that says MERGED does, as a change after the merge says so too.
fn stood<'a>(pull: &Value, events: &[&'a Value]) -> Option<Stood<'a>> {
    let head = pull["source"]["commit"]["hash"].as_str()?;
    let mut until: Option<&str> = None;
    let mut updates = Vec::new();
    for update in events.iter().filter_map(|e| e.get("update")) {
        // One that does not read may be another commit, or the merge.
        let at = moment(&update["date"])?;
        if update["state"].as_str()? == "MERGED" {
            until = Some(until.map_or(at, |first| first.min(at)));
        } else {
            let hash = update["source"]["commit"]["hash"].as_str()?;
            updates.push((at, hash, uuid(&update["author"])));
        }
    }
    updates.sort();
    let newest = updates.iter().rev();
    let (since, ..) = *newest.take_while(|(_, hash, _)| *hash == head).last()?;
    // Also before the branch went to another commit and back.
    let brought = updates.iter().filter(|(_, hash, _)| *hash == head);
    Some(Stood {
        since,
        until: until?,
        pushers: brought.map(|(.., by)| *by).collect::<Option<_>>()?,
    })
}

/// Who approved exactly what was merged, before it was: Bitbucket may keep an approval of an older text.
pub(super) fn approvers(pull: &Value, events: &[&Value]) -> Vec<String> {
    // Not all that happened is known then.
    let whole = events.len() < EVENTS;
    let stood = whole.then(|| stood(pull, events)).flatten();
    let (Some(stood), Some(author)) = (stood, uuid(&pull["author"])) else {
        return Vec::new();
    };
    let still = |who: &str| {
        let mut all = pull["participants"].as_array().into_iter().flatten();
        all.any(|p| p["approved"] == true && uuid(&p["user"]) == Some(who))
    };
    let approvals: Vec<&Value> = events.iter().filter_map(|e| e.get("approval")).collect();
    // Who approved after the merge had none when it was merged, whatever they did before.
    let before = |who: &str| {
        let mut theirs = approvals.iter().filter(|a| uuid(&a["user"]) == Some(who));
        theirs.all(|a| moment(&a["date"]).is_some_and(|at| at < stood.until))
    };
    let mut found = Vec::new();
    for approval in &approvals {
        let (Some(at), Some(who)) = (moment(&approval["date"]), uuid(&approval["user"])) else {
            continue;
        };
        let name = clean(&approval["user"]["display_name"]);
        // Nor by who wrote it, or pushed the text that was merged.
        let own = who == author || stood.pushers.contains(&who);
        let counts = at > stood.since && before(who) && !own && still(who);
        if counts && !name.is_empty() && !found.contains(&name) {
            found.push(name);
        }
    }
    found
}
