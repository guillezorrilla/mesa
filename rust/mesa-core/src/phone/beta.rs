//! `phone beta`: phone/service.ts `beta`, the form that invites to the iPhone app's TestFlight beta
//! (beta.ts `PHONE_BETA_URL`), with its QR. It opens no profile.

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;

const URL: &str = "https://forms.gle/NT6UXQe61MiSM7P26";

pub fn answer(call: &Call) -> Option<ExitCode> {
    let (svg, text) = crate::phone::qr::link_qr(URL)?;
    let text = format!(
        "{text}\nRequest an invite at {URL}, then pair with mesa phone pair or Settings > Phone > Pair phone."
    );
    Some(crate::cli::output::say_data(
        call.json,
        &json!({"url": URL, "svg": svg}),
        &text,
    ))
}
