//! packages/core/src/phone/serve/prs.ts `answerPrs`: the review queue and a merge from the phone,
//! through the owners `mesa prs` and `prs merge` use (prs.rs, pr_merge.rs).

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::phone_answer::{command, run};

/// Answers a PR call; `None` for a method that is none.
/// shortcut: one PR's detail, patch, review start, drafts, thread resolution and event send
/// (pr, prChanges, prDiff, prStart, prDiscard, prReply, prResolve, prSend) need prs show, diff,
/// start, draft, discard and resolve, which no Rust owner answers yet: they refuse plainly until
/// those commands are ported.
pub fn answer(call: &Call, asked: &Value) -> Option<Result<Value, String>> {
    let method = asked["method"].as_str()?;
    Some(match method {
        "prs" => command(call, &["prs"], &[]).map(|list| queue(&list)),
        "prMerge" => merge(call, asked),
        "pr" | "prChanges" | "prDiff" | "prStart" | "prDiscard" | "prReply" | "prResolve"
        | "prSend" => Err(format!("mesa phone serve does not answer {method} yet")),
        _ => return None,
    })
}

/// The `prs` answer: each PR as the phone lists it, and why a project's could not be read.
fn queue(list: &Value) -> Value {
    let all = |k: &str| list[k].as_array().cloned().unwrap_or_default();
    let prs: Vec<Value> = all("prs")
        .iter()
        .map(|p| {
            json!({"project": p["project"], "number": p["number"], "title": p["title"],
            "author": p["author"], "branch": p["branch"], "bucket": p["bucket"],
            "updatedAt": p["updatedAt"], "url": p["url"]})
        })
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
        .chain(all("problems").iter().map(|p| {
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
        Err(e) => Err(crate::host::js_string(&e["message"])),
    }
}
