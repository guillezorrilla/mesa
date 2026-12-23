//! `mesa library adopt`: a repository that has Skills already made the company's library where it is, by a
//! pull request that adds `library.yaml`. Nobody gets anything before the company merged it.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::host::merges::Stands;
use crate::library::people::desk::failed;
use crate::library::place::Place;
use crate::library::repo::Repo;
use crate::library::setup::found::{self, Found};
use crate::library::setup::invitation::Invitation;

/// The pull request that was opened and is not merged yet.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    pub url: String,
    repository: String,
    host: String,
    name: String,
    number: u64,
    /// Its page.
    page: String,
    /// The Skills left out until they are mended, each with why.
    leaves_out: Vec<Value>,
}

fn file(call: &Call) -> std::path::PathBuf {
    Place::here(call).dir.join("asked.json")
}

/// The one this profile waits for.
pub fn waiting(call: &Call) -> Option<Asked> {
    serde_json::from_slice(&std::fs::read(file(call)).ok()?).ok()
}

/// `mesa library look`.
pub fn look(call: &Call) -> Result<(Value, String), Failure> {
    found::read(call, call.arg("repository"), |repo, found| {
        Ok(found.said(repo))
    })
}

pub fn adopt(call: &Call) -> Result<(Value, String), Failure> {
    crate::library::setup::start::none_yet(call)?;
    found::read(call, call.arg("repository"), |repo, found| {
        if found.library.is_some() {
            return begin(call, found);
        }
        let asked = waiting(call).filter(|asked| asked.url == found.url);
        let stands = asked
            .as_ref()
            .map(|asked| found.at.stands(asked.number).map_err(failed));
        let stands = stands.transpose()?;
        if call.values.given("merged") {
            return Err(unmerged(found, stands));
        }
        // Still open, so it is the one to merge.
        let open = |s: &Stands| matches!(s, Stands::Open | Stands::Approved | Stands::Changes);
        let asked = match asked.filter(|_| stands.as_ref().is_some_and(open)) {
            Some(asked) => asked,
            None => ask(call, repo, found)?,
        };
        let text = format!(
            "Opened {}\nNobody gets the skills until it is merged. Then: mesa library adopt {} --merged",
            asked.page, asked.url
        );
        Ok((json!({"adopted": false, "asked": asked}), text))
    })
}

fn unmerged(found: &Found, stands: Option<Stands>) -> Failure {
    let host = found.at.host.name();
    let why = match stands {
        Some(Stands::Closed) => {
            "The pull request was closed without a merge. Go back to open another.".to_owned()
        }
        Some(Stands::Merged) => format!(
            "It is merged, but not into the branch main of {}, or library.yaml was taken out again.",
            found.at.repository()
        ),
        _ => format!("It is not merged yet. Merge it on {host}, then try again."),
    };
    Failure::new("not_merged", why)
}

/// The pull request: the one new file, on a branch of its own.
fn ask(call: &Call, repo: &Repo, found: &Found) -> Result<Asked, Failure> {
    let name = call.values.value("name").unwrap_or_default();
    if crate::library::versions::content::about(name, &[]).is_none() {
        return Err(Failure::usage(
            "--name is the company's name, in at most 60 plain characters",
        ));
    }
    let tree = found.as_library(repo, name).map_err(Failure::usage)?;
    let me = found.at.host.me().map_err(failed)?;
    let title = "Share the skills here with everyone through Mesa";
    let plain = |text: &str| text.replace('`', "'");
    let out: Vec<String> = found
        .leaves_out()
        .iter()
        .map(|(name, why)| format!("- `{}`: {}", plain(name), plain(why)))
        .collect();
    let list = out.join("\n");
    let left = match out.len() {
        0 => String::new(),
        1 => format!(
            "\n\nMesa does not share this one as it is. It stays here as before:\n\n{list}\n\nTo share it later, mend it and take its name out of `library.yaml`."
        ),
        _ => format!(
            "\n\nMesa does not share these as they are. They stay here as before:\n\n{list}\n\nTo share one later, mend it and take its name out of `library.yaml`."
        ),
    };
    let why = format!(
        "This adds one file, `library.yaml`, and changes nothing else. Once it is merged, the company's people can join this repository in Mesa, and what is merged into `skills/` from then on reaches their Macs.{left}"
    );
    let unwritten = || Failure::internal("git could not write the change");
    let message = format!("{title}\n\n{why}\n");
    let commit = repo.commit(&tree, Some(&found.tip), &message, &me);
    let commit = commit.ok_or_else(unwritten)?;
    let branch = format!("mesa/library-{}", &commit[..8]);
    let unsent = |why: String| Failure::internal(format!("No pull request was opened: {why}"));
    repo.send(&found.url, &commit, &format!("refs/heads/{branch}"))
        .map_err(unsent)?;
    let (number, _) = found.at.propose(&branch, title, &why).map_err(|refusal| {
        repo.unsend(&found.url, &branch);
        unsent(failed(refusal).message)
    })?;
    let left = found.skills.iter().filter(|s| !s.setup && s.why.is_some());
    let asked = Asked {
        url: found.url.clone(),
        repository: found.at.repository(),
        host: found.at.host.name().into(),
        name: name.into(),
        number,
        page: found.at.pull_page(number),
        leaves_out: left
            .map(|s| json!({"name": s.name, "why": s.why}))
            .collect(),
    };
    let file = file(call);
    let folder = file.parent().map(std::fs::create_dir_all);
    folder
        .transpose()
        .map_err(|e| Failure::internal(e.to_string()))?;
    let text = serde_json::to_vec_pretty(&asked).unwrap_or_default();
    crate::shared::state::written(&file, &text, 0o600)?;
    crate::library::audit::done(
        call,
        "library.adoption_proposed",
        &asked.repository,
        json!({"number": number}),
    );
    Ok(asked)
}

/// The library that is there now, with this Mac in it.
fn begin(call: &Call, found: &Found) -> Result<(Value, String), Failure> {
    if !found.private {
        return Err(Failure::usage(format!(
            "Anyone can read {}. Make it private at {} first.",
            found.at.repository(),
            found.at.host.name()
        )));
    }
    let invitation = Invitation {
        url: found.url.clone(),
        start: found.tip.clone(),
        name: found.library.clone().unwrap_or_default(),
        from: found.at.host.me().ok().map(|me| me.login),
    };
    let asks = found.at.asks_approval().ok().flatten();
    let mut data = crate::library::setup::start::begun(call, &invitation, asks)?;
    let _ = std::fs::remove_file(file(call));
    data["adopted"] = json!(true);
    let text = format!(
        "{}'s library is ready, in {}. Send your people this:\n{}",
        invitation.name,
        found.at.repository(),
        invitation.link()
    );
    Ok((data, text))
}
