//! A Company library at Bitbucket Cloud, through twg, Atlassian's own tool, as Mesa's reviews go there:
//! the repository, its pull requests, and whether an approval is asked for. twg reads the rules of a
//! branch and cannot set them, so a person sets those at Bitbucket.

use serde_json::Value;

use crate::library::host::{Account, Host, Place, Refusal};
use crate::library::host_merges::{Merge, Stands};
use crate::prs::bitbucket::{BATCH, open_ids, user};

fn twg(args: &[&str]) -> Result<Value, Refusal> {
    let said = match crate::prs::bitbucket::twg(args) {
        Some(Ok(mut answer)) => {
            let inner = answer.as_object_mut().and_then(|all| all.remove("data"));
            return Ok(inner.unwrap_or(answer));
        }
        Some(Err((_, said))) => said,
        None => None,
    };
    let said = said.unwrap_or_else(|| "Bitbucket's twg tool did not answer".into());
    let said = crate::shared::untrusted::clean(&said);
    Err(Refusal {
        host: Host::Bitbucket,
        status: None,
        said: said.chars().take(300).collect(),
    })
}

fn unread() -> Refusal {
    Refusal {
        host: Host::Bitbucket,
        status: None,
        said: "Bitbucket's answer does not read".into(),
    }
}

fn clean(text: &Value) -> String {
    crate::shared::untrusted::clean(text.as_str().unwrap_or_default())
}

/// What a read of several answers, each one's own part.
fn each(answer: Value) -> Vec<Value> {
    match answer {
        Value::Array(all) => all.into_iter().flat_map(each).collect(),
        Value::Object(mut one) => match one.remove("items").or_else(|| one.remove("data")) {
            Some(inner) => each(inner),
            None => vec![Value::Object(one)],
        },
        _ => Vec::new(),
    }
}

/// The account this Mac is signed in to.
pub fn me() -> Result<Account, Refusal> {
    let who = twg(&["whoami"])?;
    let id = who["accountId"].as_str().ok_or_else(unread)?;
    let name: String = clean(&who["name"])
        .chars()
        .filter(|c| !"<>\n".contains(*c))
        .collect();
    let login = Some(name.trim()).filter(|name| !name.is_empty());
    Ok(Account {
        host: Host::Bitbucket,
        id: id.into(),
        login: login.ok_or_else(unread)?.into(),
    })
}

/// A moment of Bitbucket's own clock, to the second; none for one written in another way.
fn moment(at: &Value) -> Option<&str> {
    let at = at.as_str()?;
    (at.ends_with("+00:00") || at.ends_with('Z')).then(|| at.get(..19))?
}

/// Since when the newest commit of `pull` is the one that was merged, and who brought it.
fn settled<'a>(pull: &Value, events: &[&'a Value]) -> Option<(&'a str, String)> {
    let head = pull["source"]["commit"]["hash"].as_str()?;
    let update = |e: &&'a Value| {
        let update = e.get("update")?;
        let hash = update["source"]["commit"]["hash"].as_str();
        Some((moment(&update["date"])?, hash?, user(&update["author"])))
    };
    let mut updates: Vec<(&str, &str, Option<String>)> = events.iter().filter_map(update).collect();
    updates.sort();
    let last = updates
        .iter()
        .rev()
        .take_while(|(_, hash, _)| *hash == head);
    last.last().and_then(|(at, _, by)| Some((*at, by.clone()?)))
}

/// Who approved exactly what was merged, before it was: Bitbucket may keep an approval of an older text.
fn approvers(pull: &Value, events: &[&Value]) -> Vec<String> {
    // Not all that happened is known then.
    let since = Some(events.len()).filter(|n| *n < EVENTS);
    let since = since.and_then(|_| settled(pull, events));
    let (Some((since, pusher)), Some(until)) = (since, moment(&pull["closed_on"])) else {
        return Vec::new();
    };
    // Nor by who wrote it, or pushed the text that was merged.
    let own = [user(&pull["author"]), Some(pusher)];
    let still = |who: &String| {
        let mut all = pull["participants"].as_array().into_iter().flatten();
        all.any(|p| p["approved"] == true && user(&p["user"]).as_ref() == Some(who))
    };
    let mut found = Vec::new();
    for approval in events.iter().filter_map(|e| e.get("approval")) {
        let (Some(at), Some(who)) = (moment(&approval["date"]), user(&approval["user"])) else {
            continue;
        };
        let name = clean(&approval["user"]["display_name"]);
        let counts = at > since && at <= until && !own.contains(&Some(who.clone())) && still(&who);
        if counts && !name.is_empty() && !found.contains(&name) {
            found.push(name);
        }
    }
    found
}

/// Whether `pattern`, a branch name with `*`, is one for the main branch.
fn holds_main(pattern: &str) -> bool {
    fn same(pattern: &[u8], name: &[u8]) -> bool {
        match pattern.split_first() {
            None => name.is_empty(),
            Some((b'*', rest)) => (0..=name.len()).any(|n| same(rest, &name[n..])),
            Some((c, rest)) => name.first() == Some(c) && same(rest, &name[1..]),
        }
    }
    pattern.len() < 40 && same(pattern.as_bytes(), b"main")
}

/// Whether `rules` let nothing into the main branch without an approval: nobody writes to it directly,
/// a merge needs one, a later push takes it away, and that is enforced, as without it Bitbucket only
/// warns. One that cannot be told is none.
fn asks(rules: &[Value]) -> bool {
    let main = |kind: &str| {
        let ours = rules.iter().filter(move |r| {
            r["kind"] == kind
                && r["branch_match_kind"] == "glob"
                && r["pattern"].as_str().is_some_and(holds_main)
        });
        ours.collect::<Vec<&Value>>()
    };
    let nobody = |r: &&Value| {
        let none = |who: &str| r[who].as_array().is_some_and(Vec::is_empty);
        none("users") && none("groups")
    };
    // A rule for a type of branch may be one for main too, and lets in whom it names.
    let by_type = |r: &&Value| r["kind"] == "push" && r["branch_match_kind"] != "glob";
    let resets = [
        "reset_pullrequest_approvals_on_change",
        "smart_reset_pullrequest_approvals",
    ];
    let (push, approve) = (main("push"), main("require_approvals_to_merge"));
    !push.is_empty()
        && push.iter().all(nobody)
        && rules.iter().filter(by_type).all(|r| nobody(&r))
        && resets.iter().any(|kind| !main(kind).is_empty())
        && approve.iter().any(|r| r["value"].as_u64() >= Some(1))
        && !main("enforce_merge_checks").is_empty()
}

/// The most events of one pull request that are read.
const EVENTS: usize = 50;

fn merge(pull: &Value, events: &[Value], page: impl Fn(u64) -> String) -> Option<Merge> {
    let id = pull["id"].as_u64()?;
    let commit = pull["merge_commit"]["hash"].as_str()?;
    let plain = commit.len() >= 12 && commit.bytes().all(|b| b.is_ascii_hexdigit());
    let main = pull["destination"]["branch"]["name"] == "main";
    (plain && main && pull["state"] == "MERGED").then_some(())?;
    let its = events.iter().filter(|e| e["pull_request"]["id"] == id);
    Some(Merge {
        commit: commit.into(),
        title: clean(&pull["title"]),
        author: clean(&pull["author"]["display_name"]),
        approvers: approvers(pull, &its.collect::<Vec<_>>()),
        url: page(id),
    })
}

/// What Bitbucket does for a library at `Place`.
impl Place {
    fn pulls_at_bitbucket(&self, args: &[&str]) -> Result<Value, Refusal> {
        let repo = self.repository();
        twg(&[&["bitbucket", "pull-requests"], args, &["--repo", &repo]].concat())
    }

    /// A new private repository. One that is there already is not looked into.
    pub(super) fn made_at_bitbucket(&self) -> Result<(), String> {
        let repo = ["bitbucket", "repo"];
        let create = [
            "create",
            &self.name,
            "--workspace",
            &self.owner,
            "--private",
        ];
        twg(&[&repo[..], &create].concat()).map_err(|r| {
            format!(
                "Bitbucket did not make the repository: {}. If there is one with this name, give another with --repository",
                r.said.trim_end_matches('.')
            )
        })?;
        if !self.is_private_at_bitbucket().map_err(|r| r.said)? {
            return Err(format!(
                "Bitbucket does not say that {} is private; nothing was put in it",
                self.repository()
            ));
        }
        Ok(())
    }

    pub(super) fn is_private_at_bitbucket(&self) -> Result<bool, Refusal> {
        let about = twg(&["bitbucket", "repo", "get", "--repo", &self.repository()])?;
        Ok(about["is_private"] == true)
    }

    pub(super) fn asks_approval_at_bitbucket(&self) -> Result<bool, Refusal> {
        let query = ["bitbucket", "repo", "branch-restriction", "query"];
        let repo = self.repository();
        let rules = twg(&[&query[..], &["--limit", "100", "--repo", &repo]].concat())?;
        let rules = rules.as_array().or(rules["values"].as_array());
        Ok(asks(rules.ok_or_else(unread)?))
    }

    pub(super) fn proposed_at_bitbucket(
        &self,
        head: &str,
        title: &str,
        why: &str,
    ) -> Result<u64, Refusal> {
        let (title, why) = (format!("--title={title}"), format!("--description={why}"));
        let to = ["--source", head, "--dest", "main", "--close-source-branch"];
        let made = self.pulls_at_bitbucket(&[&["create", &title, &why], &to[..]].concat())?;
        if let Some(id) = made["id"].as_u64() {
            return Ok(id);
        }
        let open = self.pulls_at_bitbucket(&["query", "--state", "OPEN", "--source", head])?;
        let ids = open_ids(&open).unwrap_or_default();
        let id = ids.first().and_then(|id| id.parse().ok());
        id.ok_or_else(unread)
    }

    pub(super) fn closed_at_bitbucket(&self, number: u64) -> Result<(), Refusal> {
        let number = number.to_string();
        self.pulls_at_bitbucket(&["decline", &number]).map(|_| ())
    }

    pub(super) fn stands_at_bitbucket(&self, number: u64) -> Result<Stands, Refusal> {
        let pull = self.pulls_at_bitbucket(&["get", &number.to_string()])?;
        let pull = each(pull).into_iter().next().ok_or_else(unread)?;
        let author = user(&pull["author"]);
        let others = pull["participants"].as_array().into_iter().flatten();
        let others: Vec<&Value> = others.filter(|p| user(&p["user"]) != author).collect();
        Ok(match pull["state"].as_str() {
            Some("MERGED") => Stands::Merged,
            Some("DECLINED" | "SUPERSEDED") => Stands::Closed,
            Some("OPEN") if others.iter().any(|p| p["state"] == "changes_requested") => {
                Stands::Changes
            }
            Some("OPEN") if others.iter().any(|p| p["approved"] == true) => Stands::Approved,
            Some("OPEN") => Stands::Open,
            _ => return Err(unread()),
        })
    }

    /// shortcut: the newest 25 alone; an older one is shown without its approver. Read more once a
    /// library has that many between two looks of a Mac.
    pub(super) fn merges_at_bitbucket(&self) -> Result<Vec<Merge>, Refusal> {
        let most = BATCH.to_string();
        let query = [
            "query", "--state", "MERGED", "--dest", "main", "--limit", &most,
        ];
        let ids = open_ids(&self.pulls_at_bitbucket(&query)?).ok_or_else(unread)?;
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let pulls = each(self.pulls_at_bitbucket(&[&["get"], &ids[..]].concat())?);
        let events = EVENTS.to_string();
        let events = [&["activity"], &ids[..], &["--limit", &events]].concat();
        let events = each(self.pulls_at_bitbucket(&events)?);
        let all = pulls.iter();
        Ok(all
            .filter_map(|pull| merge(pull, &events, |id| self.pull_page(id)))
            .collect())
    }
}

#[cfg(test)]
#[path = "host_bitbucket_tests.rs"]
mod tests;
