//! The one command a person pastes into AWS CloudShell or Google Cloud Shell.

use super::choice::Choice;
use super::provider::Provider;
use crate::sessions::share::link::SITES;

/// The whole of it is one here-document, so a paste that is cut short runs nothing. Its first line has
/// all that the person chose, each checked by `Choice`: none can hold a quote, a space or a line's end.
pub(super) fn of(choice: &Choice) -> Option<String> {
    let body = match choice.provider {
        Provider::Aws => include_str!("aws.sh"),
        Provider::Gcs => include_str!("gcs.sh"),
        Provider::R2 | Provider::B2 => return None,
    };
    let days = choice.days.map(|d| d.to_string()).unwrap_or_default();
    let Choice {
        bucket,
        place,
        folder,
        key,
        make,
        ..
    } = choice;
    let make = make.word();
    let [page, before] = SITES;
    Some(format!(
        "bash <<'MESA'\nname='{bucket}' region='{place}' folder='{folder}' days='{days}' key='{key}' make='{make}' page='{page}' before='{before}'\n{body}MESA\n"
    ))
}
