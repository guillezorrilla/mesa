//! packages/core/src/phone/serve/prs.ts `answerPrs`: the review queue, one PR's screen, its
//! changes and a file's patch, a review started, a draft discarded, a reply drafted, a thread
//! resolved, a merge, and the PR's news sent to its session; through the owners `mesa prs`, `prs
//! show|diff|start|discard|draft|resolve|merge` and `pr-events --deliver` use (prs/list/, prs/show/,
//! prs/changes/diff.rs, prs/review/start.rs, prs/drafts/, prs/resolve.rs, prs/merge/, pr_events/delivery.rs).

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::phone::answer::{command, run};

/// Answers a PR call; `None` for a method that is none.
pub fn answer(call: &Call, asked: &Value) -> Option<Result<Value, String>> {
    let method = asked["method"].as_str()?;
    let project = asked["project"].as_str().unwrap_or_default();
    let number = asked["number"].to_string();
    let target = [project, number.as_str()];
    let text = |k: &str| asked[k].as_str().unwrap_or_default().to_owned();
    Some(match method {
        "prs" => command(call, &["prs"], &[]).map(|list| queue(&list)),
        "prMerge" => merge(call, asked),
        "pr" => pr(call, &target),
        "prChanges" => changes(call, project, &asked["number"]),
        "prDiff" => diff(call, project, asked),
        "prStart" => command(call, &["prs", "start", start_mode(asked)], &target).map(
            |s| json!({"session": s["session"], "existing": s["existing"], "mode": s["mode"]}),
        ),
        "prDiscard" => command(
            call,
            &["prs", "discard"],
            &[project, &number, &text("draft")],
        )
        .map(|_| json!({})),
        "prReply" => {
            let (body, to) = (
                format!("--text={}", text("text")),
                format!("--reply-to={}", text("thread")),
            );
            command(call, &["prs", "draft", &body, &to], &target).and_then(|left| match left["id"]
                .as_str()
            {
                Some(_) => Ok(json!({"id": left["id"]})),
                None => Err("the reply was not drafted".into()),
            })
        }
        "prResolve" => {
            let words: &[&str] = if asked["resolved"] == false {
                &["prs", "resolve", "--reopen"]
            } else {
                &["prs", "resolve"]
            };
            command(call, words, &[project, &number, &text("thread")])
                .map(|r| json!({"resolved": r["resolved"]}))
        }
        "prSend" => send(call, &target),
        _ => return None,
    })
}

/// The phone asks which each time, so the project's usual choice never stands in.
fn start_mode(asked: &Value) -> &'static str {
    match asked["post"] == true {
        true => "--post",
        false => "--drafts",
    }
}

/// The board's rows, as the phone's PR screen reads them.
fn board(call: &Call) -> Result<Vec<Value>, String> {
    if crate::sessions::board::list::empty(call).is_some() {
        return Ok(Vec::new());
    }
    match crate::sessions::board::look::rows(call, "board") {
        Some(Ok(rows)) => Ok(rows),
        Some(Err(failed)) => Err(failed.message),
        None => Err("mesa phone serve cannot read the board".into()),
    }
}

/// `ownerOf`: the live session working on `branch` of `project`, not a review: a failed check
/// on it is that session's.
fn owner_of(rows: &[Value], project: &str, branch: &Value) -> Value {
    rows.iter()
        .find(|r| {
            crate::pr_events::scan::sendable(r)
                && !crate::shared::formats::js_json::truthy(&r["review"])
                && crate::sessions::record::holders::held(r)
                    .iter()
                    .any(|(p, w)| p == project && w["branch"] == *branch)
        })
        .map_or(Value::Null, |r| r["id"].clone())
}

/// The `pr` answer: the PR's screen, with the session working on its branch and its live review.
fn pr(call: &Call, target: &[&str]) -> Result<Value, String> {
    let pr = command(call, &["prs", "show"], target)?;
    let rows = board(call)?;
    let project = target[0];
    // Only mine, and of each only what the phone draws.
    let threads: Vec<Value> = crate::prs::show::my_threads(&pr)
        .map(|t| {
            let mut mine = json!({"id": t["id"], "path": t["path"], "line": t["line"],
                "body": t["body"], "resolved": t["resolved"]});
            if t["lastReply"].is_object() {
                mine["lastReply"] = t["lastReply"].clone();
            }
            if let Some(state) = t["verdict"]["state"].as_str() {
                mine["verdict"] = json!(state);
            }
            mine
        })
        .collect();
    let drafts: Vec<Value> = pr["drafts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| json!({"id": d["id"], "path": d["path"], "line": d["line"], "body": d["body"]}))
        .collect();
    // reviewOf: the PR's newest live review session.
    let live = rows.iter().rfind(|r| {
        r["managed"] == true
            && r["alive"] == true
            && r["project"] == project
            && r["review"]["pr"] == pr["number"]
    });
    let review = live
        .filter(|r| r["review"].is_object())
        .map_or(Value::Null, |r| {
            let state = r["lastState"]["state"].as_str().unwrap_or_default();
            let going = !matches!(state, "idle" | "done" | "failed" | "stopped");
            let working = (r["alive"] == true || state == "queued") && going;
            json!({"session": r["id"], "mode": r["review"]["mode"], "working": working})
        });
    let mut out = row(&pr);
    for k in [
        "provider",
        "state",
        "body",
        "base",
        "additions",
        "deletions",
    ] {
        out[k] = pr[k].clone();
    }
    out["files"] = json!(pr["files"].as_array().map_or(0, Vec::len));
    out["checks"] = pr["checks"].clone();
    out["checkList"] = pr["checkList"].clone();
    out["threads"] = json!(threads);
    out["drafts"] = json!(drafts);
    out["owner"] = owner_of(&rows, project, &pr["branch"]);
    out["review"] = review;
    Ok(out)
}

/// The PR's patch through its provider, and its detail when asked.
fn patch(
    call: &Call,
    project: &str,
    number: &Value,
    detail: bool,
) -> Result<(Option<Value>, String), String> {
    let n = number.as_f64().unwrap_or(f64::NAN);
    let at = crate::prs::reach::reach(call, project)
        .ok_or("mesa phone serve cannot read this project")?
        .map_err(|f| f.message)?;
    let shown = if detail {
        Some(crate::prs::show::read(call, &at, n).map_err(|f| f.message)?)
    } else {
        None
    };
    let patch = crate::prs::changes::diff::patch(&at, n).map_err(|f| f.message)?;
    Ok((shown, patch))
}

/// The `prChanges` answer: the PR's base and branch, and each file's counts.
fn changes(call: &Call, project: &str, number: &Value) -> Result<Value, String> {
    let (pr, patch) = patch(call, project, number, true)?;
    let pr = pr.unwrap_or_default();
    let files: Vec<Value> = crate::git::patch_files::patch_files(&patch)
        .into_iter()
        .map(|f| f.row())
        .collect();
    Ok(json!({"base": pr["base"], "branch": pr["branch"], "files": files, "omitted": 0}))
}

/// The `prDiff` answer: a page of one file's patch, refused when it changed since it was opened.
/// shortcut: the patch is read again, not kept from the changes call just before (`reuse`).
fn diff(call: &Call, project: &str, asked: &Value) -> Result<Value, String> {
    let (_, patch) = patch(call, project, &asked["number"], false)?;
    let path = asked["path"].as_str().unwrap_or_default();
    let file = crate::git::patch_files::patch_files(&patch)
        .into_iter()
        .find(|f| f.path == path);
    match file {
        Some(f) if asked["rev"] == f.rev.as_str() => Ok(crate::phone::answer::changes::patch_page(
            &f.lines,
            asked["from"].as_u64().unwrap_or(0) as usize,
        )),
        _ => Err(format!("{path} changed since it was opened; open it again")),
    }
}

/// The `prSend` answer: the PR's news delivered, and how its session's delivery went.
fn send(call: &Call, target: &[&str]) -> Result<Value, String> {
    let pr = command(call, &["prs", "show"], target)?;
    let delivered = command(call, &["pr-events", "--deliver"], &[])?;
    let owner = owner_of(&board(call)?, target[0], &pr["branch"]);
    let mine = delivered["deliveries"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|d| !owner.is_null() && d["session"] == owner);
    let Some(mine) = mine else {
        let reason = if owner.is_null() {
            "no live session works on this branch"
        } else {
            "nothing new on this PR waits for its session"
        };
        return Ok(json!({"status": "nothing", "reason": reason}));
    };
    let mut out = json!({"status": mine["status"], "session": mine["session"]});
    if crate::shared::formats::js_json::truthy(&mine["reason"]) {
        out["reason"] = mine["reason"].clone();
    }
    Ok(out)
}

/// `row`: a PR as the phone lists it.
fn row(p: &Value) -> Value {
    json!({"project": p["project"], "number": p["number"], "title": p["title"],
        "author": p["author"], "branch": p["branch"], "bucket": p["bucket"],
        "updatedAt": p["updatedAt"], "url": p["url"]})
}

/// The `prs` answer: each PR but my own as the phone lists it, and why a project's could not be read.
fn queue(list: &Value) -> Value {
    let all = |k: &str| list[k].as_array().cloned().unwrap_or_default();
    let prs = all("prs");
    let prs: Vec<Value> = prs
        .iter()
        .filter(|p| p["turn"] != "mine")
        .map(row)
        .collect();
    let text = |v: &Value, k: &str| v[k].as_str().map(str::to_owned);
    let problems: Vec<String> = all("blocked")
        .iter()
        .map(|b| {
            let cli = text(b, "cli").unwrap_or_else(|| "its PR CLI".into());
            let next = text(b, "next")
                .or_else(|| text(b, "state"))
                .unwrap_or_default();
            format!(
                "{}: {cli} is not ready ({next})",
                text(b, "project").unwrap_or_default()
            )
        })
        .chain(all("problems").iter().chain(&all("missing")).map(|p| {
            format!(
                "{}: {}",
                text(p, "project").unwrap_or_default(),
                text(p, "reason").unwrap_or_default()
            )
        }))
        .collect();
    json!({"prs": prs, "problems": problems})
}

/// The `prMerge` answer: merged as the phone asked, or core's refusal until confirmed.
fn merge(call: &Call, asked: &Value) -> Result<Value, String> {
    let how = format!("--{}", asked["how"].as_str().unwrap_or("squash"));
    let mut words = vec!["prs", "merge", how.as_str(), "--caller=phone"];
    if asked["confirm"] == true {
        words.push("--yes");
    }
    let number = asked["number"].to_string();
    let project = asked["project"].as_str().unwrap_or_default();
    match run(call, &words, &[project, &number], &[]) {
        Ok(merged) => {
            let r = merged.get("result").unwrap_or(&merged);
            Ok(json!({"how": r["method"], "head": r["head"]}))
        }
        Err(e)
            if matches!(
                e["details"]["refused"].as_str(),
                Some("conflicting" | "checks-failing")
            ) =>
        {
            Ok(json!({"refused": e["details"]["refused"]}))
        }
        Err(e) if e["details"]["refused"] == "blocked" => Err(held(&e["details"]["blocked"])),
        Err(e) => Err(crate::sessions::host::client::js_string(&e["message"])),
    }
}

/// Why the repository's rules hold a merge back; the phone has no yes to give for it.
fn held(blocked: &Value) -> String {
    let why = blocked.as_array().into_iter().flatten();
    let why: Vec<&str> = why.filter_map(Value::as_str).collect();
    format!("It cannot be merged yet. {}", why.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_merge_held_back_says_why_without_the_clis_words() {
        let why = json!(["It needs an approving review.", "It is still a draft."]);
        assert_eq!(
            held(&why),
            "It cannot be merged yet. It needs an approving review. It is still a draft."
        );
    }

    #[test]
    fn a_start_says_how_the_review_is_left() {
        let mode = |post: Value| start_mode(&json!({"method": "prStart", "post": post}));
        assert_eq!(mode(json!(false)), "--drafts");
        assert_eq!(mode(json!(true)), "--post");
        // Posting is only ever asked for.
        assert_eq!(mode(Value::Null), "--drafts");
    }
}
