//! `mesa git stash apply|pop|drop` (git/stash.ts `changeGitStash`): a listed stash applied by
//! its OID, then for pop and drop its ref checked again before the drop, so a conflict keeps it.

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::sessions::window::tmux::Failed;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let action = call.name.strip_prefix("git stash ")?;
    let reference = call.one("ref")?;
    let checkout = match crate::git::command::selected_checkout(call, call.one("project")?)? {
        Ok(checkout) => checkout,
        Err(code) => return Some(code),
    };
    let root = checkout["path"].as_str()?.to_owned();
    let expected = call.values.value("oid").filter(|o| !o.is_empty());
    Some(match change(&root, reference, action, expected) {
        Ok(oid) => {
            let data =
                json!({"checkout": checkout, "ref": reference, "oid": oid, "action": action});
            let text = match action {
                "apply" => format!("applied {reference}; stash kept"),
                "pop" => format!("applied and dropped {reference}"),
                _ => format!("dropped {reference}"),
            };
            crate::receipts::write::recorded(json, data, &text, (serde_json::Value::Null, None))
        }
        Err(failed) => failed.print(json),
    })
}

/// `changeGitStash`'s steps after the checkout: the stash's OID.
fn change(
    root: &str,
    reference: &str,
    action: &str,
    expected: Option<&str>,
) -> Result<String, Failed> {
    let oid = stash_oid(root, reference)?;
    if expected.is_some_and(|e| e != oid) {
        let message =
            format!("{reference} is no longer the stash you selected; list stashes again");
        return Err(Failed::new("usage", message));
    }
    if action != "drop" {
        let applied = crate::git::command::command(root, &["stash", "apply", &oid], 60)?;
        if !applied.ok {
            let message = format!(
                "stash {reference} could not be applied; it remains saved and the checkout may contain partial changes or conflicts: {}",
                applied.detail().unwrap_or_default()
            );
            return Err(Failed::new("usage", message));
        }
    }
    if action != "apply" {
        let pop = action == "pop";
        if stash_oid(root, reference)? != oid {
            let kept = if pop {
                "changes were applied, but the stash was kept"
            } else {
                "nothing was dropped"
            };
            return Err(Failed::new(
                "usage",
                format!("stash {reference} moved; {kept}"),
            ));
        }
        let dropped = crate::git::command::command(root, &["stash", "drop", reference], 5)?;
        if !dropped.ok {
            let what = if pop {
                "was applied but not dropped"
            } else {
                "was not dropped"
            };
            let message = format!(
                "stash {reference} {what}: {}",
                dropped.detail().unwrap_or_default()
            );
            return Err(Failed::new("usage", message));
        }
    }
    Ok(oid)
}

/// `stashOid`: a ref from git stash list (`stash@{N}`), resolved to its commit.
fn stash_oid(root: &str, reference: &str) -> Result<String, Failed> {
    if !stash_ref(reference) {
        return Err(Failed::new(
            "usage",
            "select a stash ref from git stash list",
        ));
    }
    let spec = format!("{reference}^{{commit}}");
    let resolved = crate::git::command::command(
        root,
        &["rev-parse", "--verify", "--end-of-options", &spec],
        5,
    )?;
    if !resolved.ok {
        return Err(Failed::new(
            "not_found",
            format!("stash {reference} is unavailable"),
        ));
    }
    Ok(crate::shared::formats::schema::js_trim(&resolved.stdout).to_owned())
}

/// `/^stash@\{\d+\}$/`, a ref from git stash list.
fn stash_ref(r: &str) -> bool {
    r.strip_prefix("stash@{")
        .and_then(|rest| rest.strip_suffix('}'))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::stash_ref;

    #[test]
    fn refs_as_git_stash_list_names_them() {
        assert!(stash_ref("stash@{0}") && stash_ref("stash@{12}"));
        assert!(!stash_ref("stash@{}") && !stash_ref("x"));
    }
}
