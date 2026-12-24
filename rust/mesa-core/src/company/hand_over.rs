//! The file for device management: made, read back, and written for its owner alone.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::draft::{Draft, EVERYONE, Secrets};
use super::parts::Part;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::managed::{Managed, mobileconfig};
use crate::shared::state::new_uuid;

/// The first picked part that has no answers yet, or why there is nothing to hand over.
fn unfinished(call: &Call, draft: &Draft) -> Option<Failure> {
    if draft.parts.is_empty() {
        return Some(Failure::usage("Pick at least one part first."));
    }
    let left = draft.parts.iter().find(|part| !done(call, draft, **part))?;
    let why = format!("{} is not finished yet.", left.title());
    Some(Failure::usage(why).with(json!({"part": left.id(), "reason": "unfinished"})))
}

pub(super) fn done(call: &Call, draft: &Draft, part: Part) -> bool {
    !draft.of(part).is_empty() && draft.looked_at(call, &[part], Secrets::Told).is_ok()
}

/// The settings of everything picked, looked at as a Mac would.
pub(super) fn whole(call: &Call, draft: &Draft) -> Result<Managed, Failure> {
    match unfinished(call, draft) {
        Some(failure) => Err(failure),
        None => draft.looked_at(call, &draft.parts, Secrets::Told),
    }
}

/// What the file holds that others should not have, in plain words; `whose` people is "your" or "our".
pub(super) fn held(managed: &Managed, whose: &str) -> Option<String> {
    let shares = managed.sets("sharing.companyKeys");
    let google = managed.sets("signIn.clientSecret");
    let shares = shares.then(|| format!("the password to everything {whose} people share"));
    let google = google.then(|| format!("the password Mesa uses for {whose} Google sign-in"));
    let all: Vec<String> = shares.into_iter().chain(google).collect();
    (!all.is_empty()).then(|| format!("This file holds {}.", all.join(" and ")))
}

/// `held`, with what to do about it.
pub(super) fn secrets(managed: &Managed) -> Option<String> {
    held(managed, "your").map(|held| {
        format!(
            "{held} Send it privately, and only to the person who looks after your Macs. Delete your copy after it is uploaded."
        )
    })
}

/// What of `managed` nobody has tried for real.
pub(super) fn untested(managed: &Managed) -> Vec<String> {
    let mut said = Vec::new();
    if let Some(provider) = crate::signin::untested(managed) {
        said.push(format!("Signing in at {provider}"));
    }
    if crate::audit::sending::sink::untested(managed) {
        said.push("Sending the record to a server or a bucket".into());
    }
    if managed.sets("broker.url") {
        said.push("A server of your own at Cloudflare".into());
    }
    let link = managed.only("library.invitation").as_str();
    let library =
        link.and_then(|link| crate::library::setup::invitation::Invitation::read(link).ok());
    if library.is_some_and(|i| {
        crate::library::host::Host::of(&i.url) == crate::library::host::Host::Bitbucket
    }) {
        said.push("At Bitbucket, an approval by a second person and rules for a branch".into());
    }
    said.push("Uploading this file to device management".into());
    said
}

/// The file's name, which is also what device management shows.
fn title(draft: &Draft) -> String {
    match draft.team == EVERYONE {
        true => format!("Mesa for {}", draft.name),
        false => format!("Mesa for {} ({})", draft.name, draft.team),
    }
}

/// What the file is saved as.
pub(super) fn file_name(draft: &Draft) -> String {
    format!("{}.mobileconfig", title(draft).replace(['/', ':'], "-"))
}

/// Makes the file and writes it to `--to`, or to Downloads.
pub(super) fn write(call: &Call, draft: &mut Draft) -> Result<(Value, String), Failure> {
    let managed = whole(call, draft)?;
    let settings = draft.tree(call, &draft.parts, Secrets::Real)?;
    let (outer, inner) = (new_uuid()?, new_uuid()?);
    let title = title(draft);
    let label = mobileconfig::Label {
        name: &title,
        id: &draft.id,
        uuids: [&outer, &inner],
    };
    let bytes = mobileconfig::made(&label, &settings)
        .map_err(|why| Failure::internal(format!("the file was not made: {why}")))?;
    let path = place(call, &file_name(draft))?;
    crate::shared::state::written(&path, &bytes, 0o600)?;
    draft.key_made |= managed.sets("sharing.companyKeys");
    draft.made = super::steps::answers(call, draft);
    draft.save(call)?;
    let secret = secrets(&managed);
    let person = !draft.needs_person() || managed.sets("org.person");
    let mut lines = vec![
        format!("Saved {}", path.display()),
        "Mesa read it back and found no mistakes. Try it on one Mac first.".into(),
    ];
    lines.extend(secret.clone());
    if !person {
        lines.push(NOBODY.into());
    }
    let data = json!({"path": path, "secret": secret, "namesPeople": person,
        "untested": untested(&managed)});
    Ok((data, lines.join("\n")))
}

pub(super) const NOBODY: &str = "The record will not say who did what: pick a product that fills in the person with --for, or add the sign-in.";

/// Where the file goes. Another file of that name is left alone.
fn place(call: &Call, name: &str) -> Result<PathBuf, Failure> {
    let path = match call.values.value("to") {
        Some(to) => PathBuf::from(crate::shared::state::absolute(to)?),
        None => {
            let home = crate::profile::context::home();
            Path::new(&home).join("Downloads").join(name)
        }
    };
    let folder = path.parent().unwrap_or(&path);
    if call.values.value("to").is_none() {
        // What is wrong with it is said below.
        let _ = std::fs::create_dir(folder);
    }
    if !folder.is_dir() {
        return Err(Failure::usage(format!(
            "There is no folder {}, so the file was not saved. Make it, then save again.",
            folder.display()
        )));
    }
    let ours = |path: &Path| std::fs::read(path).is_ok_and(|b| mobileconfig::is_ours(&b));
    match path.symlink_metadata().is_ok() && !ours(&path) {
        true => Err(Failure::usage(format!(
            "{} is there already and is no file of Mesa's. Choose another name.",
            path.display()
        ))),
        false => Ok(path),
    }
}
