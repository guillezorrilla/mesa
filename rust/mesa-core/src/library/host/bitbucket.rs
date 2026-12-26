//! A Company library at Bitbucket Cloud, through twg, Atlassian's own tool, as Mesa's reviews go there:
//! the repository, its pull requests, and whether an approval is asked for. twg reads the rules of a
//! branch and cannot set them, so a person sets those at Bitbucket.

use serde_json::Value;

use crate::library::host::bitbucket_approvals::{EVENTS, approvers, uuid};
use crate::library::host::merges::{Merge, Merges, Stands};
use crate::library::host::{Account, Host, Place, Refusal, clean};
use crate::prs::reach::bitbucket::{BATCH, LIMITED, WAIT, batch_answer, batch_with, open_ids};

fn twg(args: &[&str]) -> Result<Value, Refusal> {
    let refused = |said: String| Err(Host::Bitbucket.refusal(said));
    if !crate::shared::programs::which::on_path("twg") {
        let (_, _, install, sign_in) = crate::prs::reach::provider::cli_of("bitbucket");
        return refused(format!(
            "Mesa goes there through twg, Atlassian's own tool, which is not on this Mac. Install it with: {install}. Then run: {sign_in}, and after it: {TOKEN}"
        ));
    }
    let said = match crate::prs::reach::bitbucket::run(args) {
        Some(Ok(mut answer)) => {
            let inner = answer.as_object_mut().and_then(|all| all.remove("data"));
            return Ok(inner.unwrap_or(answer));
        }
        Some(Err((_, said))) => said,
        None => None,
    };
    let said = said.unwrap_or_else(|| "Bitbucket's twg tool did not answer".into());
    refused(match lacks(&said, args) {
        Some(lacks) => lacks,
        None => crate::shared::text::untrusted::cut_at_word(&said, 300),
    })
}

/// The command that gives twg its token for Bitbucket, which it needs beside the sign-in.
const TOKEN: &str = "twg setup bitbucket";

/// What twg lacks to answer, when it says so in `said`: the sign-in, or the token for Bitbucket. Without
/// the sign-in it asks for the token too, so it is asked who is signed in.
fn lacks(said: &str, args: &[&str]) -> Option<String> {
    let (_, whoami, _, sign_in) = crate::prs::reach::provider::cli_of("bitbucket");
    let unsigned = |said: &str| said.contains(sign_in);
    // One that it took and that may not do this is another matter, which twg explains.
    let no_token = said.contains(TOKEN) && !said.contains("denied this request");
    let signed_out = || match crate::prs::reach::bitbucket::run(whoami) {
        Some(Err((_, Some(said)))) => unsigned(&said),
        _ => false,
    };
    if unsigned(said) || no_token && args != whoami && signed_out() {
        return Some(format!(
            "twg is not signed in to Atlassian on this Mac. Run: {sign_in}, and after it: {TOKEN}. The account needs a Jira or Confluence site: one that has Bitbucket alone cannot sign in"
        ));
    }
    no_token.then(|| {
        format!(
            "twg has no token for Bitbucket that works, which it needs beside its sign-in. Run: {TOKEN}"
        )
    })
}

fn unread() -> Refusal {
    Host::Bitbucket.unread()
}

/// What a read of several answers, each one's own part.
fn each(answer: Value) -> Vec<Value> {
    match answer {
        Value::Array(all) => all.into_iter().flat_map(each).collect(),
        // One that twg could not read says nothing of the others.
        Value::Object(one) if one.get("ok") == Some(&Value::Bool(false)) => Vec::new(),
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

fn merge(pull: &Value, events: &[Value], page: impl Fn(u64) -> String) -> Option<Merge> {
    let id = pull["id"].as_u64()?;
    let commit = pull["merge_commit"]["hash"].as_str()?;
    let plain = commit.len() >= 12 && commit.bytes().all(|b| b.is_ascii_hexdigit());
    let main = pull["destination"]["branch"]["name"] == "main";
    (plain && main && pull["state"] == "MERGED").then_some(())?;
    // One of no pull request may be a commit of this one.
    let told = events.iter().all(|e| e["pull_request"]["id"].is_u64());
    let its = events
        .iter()
        .filter(|e| told && e["pull_request"]["id"] == id);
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
            let why = format!(
                "Bitbucket did not make the repository: {}",
                r.said.trim_end_matches('.')
            );
            // What twg lacks is not mended by another name.
            if why.contains(TOKEN) {
                return why;
            }
            format!("{why}. If there is one with this name, give another with --repository")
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

    /// The branch the pull request `number` is made from.
    pub(super) fn branch_at_bitbucket(&self, number: u64) -> Option<String> {
        let pull = self.pulls_at_bitbucket(&["get", &number.to_string()]);
        let pull = each(pull.ok()?).into_iter().next()?;
        Some(pull["source"]["branch"]["name"].as_str()?.to_owned())
    }

    pub(super) fn stands_at_bitbucket(&self, number: u64) -> Result<Stands, Refusal> {
        let pull = self.pulls_at_bitbucket(&["get", &number.to_string()])?;
        let pull = each(pull).into_iter().next().ok_or_else(unread)?;
        let author = uuid(&pull["author"]);
        let others = pull["participants"].as_array().into_iter().flatten();
        let others: Vec<&Value> = others.filter(|p| uuid(&p["user"]) != author).collect();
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
    pub(super) fn merges_at_bitbucket(&self) -> Result<Merges, Refusal> {
        let most = BATCH.to_string();
        let query = [
            "query", "--state", "MERGED", "--dest", "main", "--limit", &most,
        ];
        let ids = open_ids(&self.pulls_at_bitbucket(&query)?).ok_or_else(unread)?;
        if ids.is_empty() {
            return Ok(Merges::default());
        }
        let batch = batch_with(&self.repository(), &ids, &[])
            .ok_or_else(unread)?
            .map_err(|_| unread())?;
        // Asking for the same missing number's activity would lose the other approvals too.
        let ids: Vec<&str> = ids
            .iter()
            .filter(|id| !batch.missing.contains(id))
            .map(String::as_str)
            .collect();
        let mut warnings = Vec::new();
        if !batch.missing.is_empty() {
            let numbers: Vec<_> = batch.missing.into_iter().map(Some).collect();
            warnings.push(crate::prs::list::could_not_read(&numbers));
        }
        // Activity proves approvals. Without it the merge and its link still stand.
        let events = if batch.limited {
            warnings.push(WAIT.into());
            Vec::new()
        } else if ids.is_empty() {
            Vec::new()
        } else {
            self.activity(&ids, &mut warnings)
        };
        let missing = (!warnings.is_empty()).then(|| warnings.join(" "));
        let read = batch
            .prs
            .iter()
            .filter_map(|pull| merge(pull, &events, |id| self.pull_page(id)))
            .collect();
        Ok(Merges { read, missing })
    }

    fn activity(&self, ids: &[&str], warnings: &mut Vec<String>) -> Vec<Value> {
        let limit = EVENTS.to_string();
        let repo = self.repository();
        let mut args = vec!["bitbucket", "pull-requests", "activity"];
        args.extend_from_slice(ids);
        args.extend(["--limit", &limit, "--repo", &repo]);
        let failed = "Could not read Bitbucket pull request activity.";
        match batch_answer(&args) {
            Some(Ok(answer)) => {
                if answer["partial"] == true {
                    warnings.push(failed.into());
                }
                each(answer)
            }
            failure => {
                let wait = matches!(failure, Some(Err((LIMITED, _))));
                warnings.push(if wait { WAIT } else { failed }.into());
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
#[path = "bitbucket_tests.rs"]
mod tests;
