//! `mesa share store test`: a small object put into the person's bucket, read back as a browser would,
//! asked for as a stranger would, and deleted. Each check says what is wrong.

use std::process::ExitCode;

use serde_json::{Value, json};

use super::bucket::{Bucket, asked, asked_from};
use super::link::SITES;
use super::place::{To, with_file};
use super::setup::Provider;
use super::sigv4::Keys;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::profile::managed::Managed;
use crate::shared::http::Binary;

const TIDES: &[u8] = b"A test of Mesa's share store. It is safe to delete.";

/// One check's name, and what is wrong when it did not pass.
pub(super) type Check = (&'static str, Result<(), Failure>);

fn bad(reason: &str, message: String) -> Failure {
    Failure::usage(message).with(json!({"reason": reason}))
}

pub(super) fn checks(
    bucket: &Bucket,
    keys: &Keys,
    root: &std::path::Path,
) -> Result<Vec<Check>, Failure> {
    let id = super::seal::new_id()?;
    let sent = with_file(root, TIDES, |file| {
        bucket.call(keys, To::Send, &id, Some(file))
    });
    if sent.is_err() {
        return Ok(vec![("upload", sent)]);
    }
    let mut checks = vec![("upload", sent)];
    let (address, _) = bucket.address(keys, &id, 1)?;
    let read = asked("GET", &address.url, &address.host, None);
    let unread = || bad("cors", "not checked, as the object did not read".to_owned());
    let (read, page) = match read {
        Ok(answer) if answer.status == 200 && answer.body == TIDES => {
            // In a bucket from before mesaai.dev the page's first address alone may read, and the page
            // goes back there by itself (site/share/page.js).
            let lets = |answer: &Binary, site: &str| {
                let allowed = answer.header("access-control-allow-origin");
                allowed.is_some_and(|allowed| allowed == "*" || allowed == site)
            };
            let [now, before] = SITES;
            let page = lets(&answer, now)
                || asked_from(before, "GET", &address.url, &address.host, None)
                    .is_ok_and(|answer| lets(&answer, before));
            let page = page.then_some(());
            let message = "the bucket does not let Mesa's page read it: add the CORS rule below";
            (Ok(()), page.ok_or_else(|| bad("cors", message.to_owned())))
        }
        Ok(answer) => {
            let message = format!(
                "a signed link does not read the object (the bucket answered {}): let the access key get objects under the prefix",
                answer.status
            );
            (Err(bad("permission", message)), Err(unread()))
        }
        Err(failure) => (Err(failure), Err(unread())),
    };
    checks.extend([("read", read), ("cors", page)]);
    checks.push(("private", private(bucket, keys, &id, root)));
    checks.push(("delete", bucket.call(keys, To::Remove, &id, None)));
    // Another S3 store may have no way to say less, so nothing is asked of it.
    if let Some(provider) = Provider::of(bucket) {
        let can = bucket.excess(keys, provider.narrows())?;
        let message = format!(
            "This key can do more than it needs: it can {}.",
            can.join(" and ")
        );
        let done = if can.is_empty() {
            Ok(())
        } else {
            Err(bad("too_much", message))
        };
        checks.push(("rights", done));
    }
    Ok(checks)
}

/// Whether a stranger can read, list or write the bucket.
fn private(bucket: &Bucket, keys: &Keys, id: &str, root: &std::path::Path) -> Result<(), Failure> {
    let host = bucket.shown();
    let open = |method: &str, id: Option<&str>, file: Option<&std::path::Path>| {
        asked(method, &bucket.unsigned(id), &host, file).map(|a| (200..300).contains(&a.status))
    };
    let mut can = Vec::new();
    if open("GET", Some(id), None)? {
        can.push("read");
    }
    if open("GET", None, None)? {
        can.push("list");
    }
    let other = super::seal::new_id()?;
    if with_file(root, TIDES, |file| open("PUT", Some(&other), Some(file)))? {
        can.push("write");
        bucket.call(keys, To::Remove, &other, None)?;
    }
    if can.is_empty() {
        return Ok(());
    }
    let message = format!(
        "anyone can {} this bucket: turn its public access off",
        can.join(" and ")
    );
    Err(bad("public", message))
}

/// The bucket `managed` names tried with the key this Mac has for it: why it cannot be the company's, or
/// nothing. That a browser cannot read it is no fault there, as a company's shares open in Mesa alone.
pub(crate) fn trial(call: &Call, managed: &Managed) -> Result<(), Failure> {
    let bucket = managed.profile("sharing.bucket").and_then(Bucket::of);
    let bucket = bucket.ok_or_else(|| Failure::usage("no bucket is named"))?;
    let keys = super::bucket_keys::of(call, &bucket)?.ok_or_else(|| {
        let why = format!(
            "This Mac has no key for {}. Set your storage up again.",
            bucket.shown()
        );
        bad("no_key", why)
    })?;
    let root = crate::profile::context::path_of(call, "root");
    let checks = checks(&bucket, &keys, std::path::Path::new(&root))?;
    let mut wrong = checks.into_iter().filter(|(check, _)| *check != "cors");
    wrong.find_map(|(_, done)| done.err()).map_or(Ok(()), Err)
}

pub(super) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("mesa share store test")?;
    crate::profile::managed::rules::on("sharing.enabled")?;
    let (bucket, keys) = super::own::opened(call)?;
    let root = crate::profile::context::path_of(call, "root");
    let mut checks = checks(&bucket, &keys, std::path::Path::new(&root))?;
    // A key made by hand, before Mesa had steps for one, works as it did.
    if crate::profile::config::opened(call)?["sharing"]["bucket"]["made"].is_null() {
        checks.retain(|(check, _)| *check != "rights");
    }
    let data = report(&bucket, &checks);
    let mut lines: Vec<String> = checks
        .iter()
        .map(|(check, done)| match done {
            Ok(()) => format!("ok    {check}"),
            Err(why) => format!("fail  {check}: {}", why.message),
        })
        .collect();
    if checks
        .iter()
        .any(|(check, done)| *check == "cors" && done.is_err())
    {
        lines.push(format!("\nThe bucket's CORS rule:\n{}", bucket.cors_rule()));
    }
    let said = say_data(call.json, &data, &lines.join("\n"));
    Ok(if data["passed"] == true {
        said
    } else {
        ExitCode::FAILURE
    })
}

/// Every check, as `--json` gives it.
pub(super) fn report(bucket: &Bucket, checks: &[Check]) -> Value {
    let passed = checks.iter().all(|(_, done)| done.is_ok());
    let rows: Vec<Value> = checks
        .iter()
        .map(|(check, done)| match done {
            Ok(()) => json!({"check": check, "ok": true}),
            Err(why) => json!({"check": check, "ok": false, "message": why.message,
                "reason": why.details.as_ref().map(|d| &d["reason"])}),
        })
        .collect();
    json!({"passed": passed, "bucket": bucket.shown(), "checks": rows, "corsRule": bucket.cors_rule()})
}
