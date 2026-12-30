//! A request share holds only the canonical Postman skeleton. Never serialize the draft into a share.
use super::audience::Audience;
use super::place::Place;
use super::seal::{Key, SEALED_MAX, scope, sealing};
use super::{kept, publish};
use crate::api;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::cli::piped::read_stdin_up_to;
use crate::profile::context::person_only;
use crate::receipts::write::{Action, record_or_warn, recorded};
use crate::shared::hash::sha256;
use serde_json::{Value, json};
use std::process::ExitCode;

pub(super) const VERSION: u64 = 3;

fn bundle(request: api::Request, paths: bool) -> Result<Value, Failure> {
    let template = api::request_template(request, paths).map_err(Failure::usage)?;
    Ok(json!({"version":VERSION,"kind":"apiRequest","template":template}))
}

// A link may have been written by anyone. Rebuild the template and reject every extra field.
pub(super) fn read(value: Value) -> Result<Value, Failure> {
    let invalid = || Failure::usage("This share does not hold a safe API request template.");
    if value["kind"] != "apiRequest" || value.to_string().len() > SEALED_MAX {
        return Err(invalid());
    }
    let template = &value["template"];
    let mut preview = api::import::parse(&template.to_string()).map_err(|_| invalid())?;
    let request = preview
        .collections
        .pop()
        .and_then(|mut collection| collection.requests.pop())
        .ok_or_else(invalid)?;
    if bundle(request.clone(), false)? != value && bundle(request, true)? != value {
        return Err(invalid());
    }
    Ok(value)
}

pub(super) fn share(call: &Call) -> Result<ExitCode, Failure> {
    person_only("mesa share request")?;
    scope::enabled(call)?;
    let project = call.values.value("project");
    let pinned = scope::pinned(call, project, true)?;
    let place = Place::chosen(call, pinned.as_deref())?;
    let audience = Audience::chosen(None)?;
    let days = place.lasts(publish::DAYS)?;
    const MAX_INPUT: u64 = 8 << 20;
    let input = read_stdin_up_to(MAX_INPUT + 1)
        .filter(|v| v.len() <= MAX_INPUT as usize)
        .ok_or_else(|| Failure::usage("Pipe one API Studio request up to 8 MiB."))?;
    let request = serde_json::from_slice::<api::Request>(&input)
        .map_err(|_| Failure::usage("Pipe one API Studio HTTP request as JSON."))?;
    let paths = call.values.given("paths");
    let payload = bundle(request, paths)?;
    let plain = payload.to_string();
    if plain.len() > SEALED_MAX {
        return Err(Failure::usage(
            "The request template is too large to share.",
        ));
    }
    let mut data = json!({"store":place.name(),"own":place.is_own(),"ownServer":place.is_own_server(),
        "days":days,"audience":audience.name(),"reads":audience.reads("the link")});
    // A change to a redacted field still invalidates the person's confirmation.
    let expect = sha256(
        json!([sha256(&input), project, paths, data, payload])
            .to_string()
            .as_bytes(),
    );
    if !call.values.given("yes") {
        data["template"] = payload["template"].clone();
        data["expect"] = json!(expect);
        let text = format!(
            "{}\n{} at {} for {days} days. Nothing sent. Confirm with --yes --expect={expect}.",
            data["template"],
            audience.reads("the link"),
            place.name()
        );
        return Ok(say_data(call.json, &data, &text));
    }
    if call.values.value("expect") != Some(expect.as_str()) {
        return Err(Failure::usage(
            "Review the current request and sharing destination before publishing. Nothing sent.",
        ));
    }
    kept::read(call)?;
    let key = Key::new()?;
    let bytes = audience.seal(&key, plain.as_bytes())?;
    if bytes.len() > SEALED_MAX && bytes.len() > place.most() {
        return Err(Failure::usage("The sealed request is too large to share."));
    }
    let share = json!({"kind":"apiRequest","audience":audience.name(),"bytes":bytes.len()});
    let (link, _, expires) = publish::upload(call, &place, key, &bytes, days, share, |_| Ok(()))?;
    data["id"] = json!(link.id());
    data["expiresAt"] = json!(expires);
    data["bytes"] = json!(bytes.len());
    sealing::tell(call, "share.made", "", place.is_own(), &data);
    let action = Action {
        kind_type: "action",
        kind: "share",
        summary: format!(
            "Shared one API request template at {} until {expires}",
            place.name()
        ),
        inputs: json!({}),
        outputs: json!({"to":{"store":place.name(),"id":link.id()},"bytes":bytes.len(),"audience":audience.name()}),
        ..Action::default()
    };
    data["link"] = json!(link.url());
    Ok(recorded(
        call.json,
        data,
        &link.url(),
        record_or_warn(call, action),
    ))
}
