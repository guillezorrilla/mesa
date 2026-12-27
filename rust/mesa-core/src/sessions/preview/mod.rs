//! `mesa merge preview`: inspect the selection, then combine only the commits examined.
mod checkout;
mod heads;

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::agents::ask::{self, Named};
use crate::cli::{
    dispatch::Call,
    output::{Failure, say_data},
};
use crate::projects::check;
use crate::shared::interrupt;
use crate::shared::process::{Ran, run_group};

pub(crate) fn answer(call: &Call) -> ExitCode {
    if let Err(code) = crate::profile::config::loaded(call) {
        return code;
    }
    match preview(call) {
        Err(f) => f.answer(call.json),
        Ok(data) => {
            let code = say_data(
                call.json,
                &data,
                &serde_json::to_string_pretty(&data).unwrap_or_default(),
            );
            if data["clean"] == false || data["stale"] == true || data["check"]["ok"] == false {
                ExitCode::FAILURE
            } else {
                code
            }
        }
    }
}

fn git(
    path: &str,
    args: &[&str],
    seconds: u64,
    cancelled: &dyn Fn() -> bool,
) -> Result<Ran, Failure> {
    let args = [&["-c", "core.hooksPath=/dev/null"], args].concat();
    let result = run_group("git", &args, seconds, path, cancelled);
    running(cancelled)?;
    let ran = result.ok_or_else(|| Failure::internal("could not start git"))?;
    if ran.code.is_none() {
        return Err(Failure::internal(ran.detail().unwrap_or_default()));
    }
    Ok(ran)
}

fn running(cancelled: &dyn Fn() -> bool) -> Result<(), Failure> {
    if cancelled() {
        Err(Failure::usage("Preview cancelled"))
    } else {
        Ok(())
    }
}

fn preview(call: &Call) -> Result<Value, Failure> {
    if let Some(id) = call.values.value("cancel") {
        return Ok(json!({"cancelled":ask::cancel(call,&format!("preview-{id}"))?}));
    }
    let inspect = call.values.given("inspect");
    let check = call.values.given("check");
    if call.rest("workers").is_empty() || (inspect && check) {
        return Err(Failure::usage(
            "select workers and use --inspect or --check separately",
        ));
    }
    for key in [
        "GIT_DIR",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
        "GIT_WORK_TREE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_QUARANTINE_PATH",
    ] {
        if std::env::var_os(key).is_some() {
            return Err(Failure::usage(format!("unset {key} before previewing")));
        }
    }
    interrupt::watch_termination();
    let named = call
        .values
        .value("id")
        .map(|id| Named::begin(call, &format!("preview-{id}")))
        .transpose()?;
    let cancelled = || interrupt::pressed() || named.as_ref().is_some_and(Named::cancelled);
    let project = call.arg("project");
    let registry = crate::receipts::record_scope::registry(call)?;
    let mut heads = heads::selected(call, &registry, &cancelled)?;
    let revisions = heads::revisions(project, &heads);
    heads::inspect(&mut heads, &cancelled)?;
    let mut data = json!({
        "project": project,
        "notice": "The preview clone omits repository-local merge settings and .git/info/attributes. A merge with custom settings may differ.",
        "heads": heads,
        "overlaps": heads::overlaps(&heads, &cancelled)?,
        "revisions": revisions,
    });
    let moved = |registry: &[Value]| {
        !heads::selected(call, registry, &cancelled)
            .is_ok_and(|now| heads::revisions(project, &now) == revisions)
    };
    data["stale"] = json!(
        call.values
            .value("expect")
            .is_some_and(|expected| expected != revisions)
            || (inspect && moved(&registry))
    );
    running(&cancelled)?;
    if inspect || data["stale"] == true {
        return Ok(data);
    }
    let root = crate::profile::context::path_of(call, "root");
    let mut data = checkout::disposable(&root, &heads[0], &cancelled, |path| {
        for (i, head) in heads.iter().enumerate().skip(1) {
            running(&cancelled)?;
            let conflicts = checkout::combine(path, head, &cancelled)?;
            running(&cancelled)?;
            if !conflicts.is_empty() {
                data["clean"] = json!(false);
                data["conflict"] = json!({
                    "worker": head.id,
                    "against": heads[..i].iter().map(|h| &h.branch).collect::<Vec<_>>(),
                    "paths": conflicts,
                });
                return Ok(data);
            }
        }
        data["clean"] = json!(true);
        if check {
            let latest = crate::receipts::record_scope::registry(call)?;
            let (dir, command) = check::approved(&latest, project)?;
            if !registry
                .iter()
                .any(|e| e["name"] == project && e["path"] == dir)
                || moved(&latest)
            {
                data["stale"] = json!(true);
                return Ok(data);
            }
            running(&cancelled)?;
            data["check"] = Value::Object(check::execute(
                call,
                project,
                &command,
                path,
                check::CHECK_TIMEOUT_SECONDS,
                Some(&cancelled),
            )?);
        }
        Ok(data)
    })?;
    data["stale"] = json!(
        data["stale"] == true
            || crate::receipts::record_scope::registry(call).map_or(true, |latest| moved(&latest))
    );
    running(&cancelled)?;
    Ok(data)
}
