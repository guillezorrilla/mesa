//! What is said to a bot: text typed into its Home or a separate chat of its, or held while it is paused.

use std::process::ExitCode;

use serde_json::{Value, json};

use super::{Home, held, id_of, taking_input};
use crate::bots::crew::Crew;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, add_warning, say_data};
use crate::sessions::input::send;
use crate::sessions::start::launch::join_warnings;

/// `mesa bots ask`: the text typed into the Home as `mesa send` types it, with its checks.
pub(crate) fn ask(call: &Call) -> Result<ExitCode, Failure> {
    let text = call.arg("text");
    if crate::shared::formats::schema::js_trim(text).is_empty() {
        return Err(Failure::usage("nothing to ask: the text is empty"));
    }
    ask_text(call, call.arg("name"), text)
}

/// `text` typed into the Home of the bot `name`, or held while it is paused, and the answer.
pub(crate) fn ask_text(call: &Call, name: &str, text: &str) -> Result<ExitCode, Failure> {
    let flags = send::flags(call);
    if let Some(held) = held::hold(call, &store::get(call, name)?, None, text, &flags)? {
        let said = held::said(name);
        return Ok(say_data(call.json, &held.into(), &said));
    }
    let asked = asked(call, name, text, flags)?;
    let mut data = asked.sent.result;
    data.insert("bot".into(), json!(name));
    data.insert("home".into(), json!(asked.how));
    data.insert("receipt".into(), asked.sent.receipt);
    let mut said = format!("asked {name} in session {}", asked.session);
    let mut data = data.into();
    add_warning(&mut data, &mut said, asked.sent.warning);
    Ok(say_data(call.json, &data, &said))
}

/// What asking a bot did: the send's answer, and what opening its Home did.
pub(crate) struct Asked {
    pub session: String,
    pub how: &'static str,
    /// Just before it was typed, so what it started comes after.
    pub at: String,
    pub sent: send::Delivered,
}

/// `text` typed into the Home of the bot `name`, opened first when it is not.
pub(crate) fn asked(
    call: &Call,
    name: &str,
    text: &str,
    flags: send::Flags,
) -> Result<Asked, Failure> {
    typed(call, taking_input(call, name, None)?, text, flags)
}

/// `text` typed into the separate chat of the bot `name` that `chat` is or goes on as, while it is
/// open; into the Home otherwise.
pub(crate) fn asked_in(
    call: &Call,
    name: &str,
    chat: Option<&str>,
    text: &str,
    flags: send::Flags,
) -> Result<Asked, Failure> {
    let crew = Crew::load(call)?;
    let open = chat.and_then(|chat| crew.asker(name, chat));
    let Some(chat) = open.filter(|r| crate::bots::crew::is_separate(r)) else {
        return asked(call, name, text, flags);
    };
    typed_in(call, chat, text, flags)
}

/// `text` typed into the open session `chat` of a bot.
pub(crate) fn typed_in(
    call: &Call,
    chat: &Value,
    text: &str,
    flags: send::Flags,
) -> Result<Asked, Failure> {
    let home = Home {
        since: String::new(),
        record: chat.as_object().cloned().unwrap_or_default(),
        how: "open",
        warning: None,
    };
    typed(call, home, text, flags)
}

/// What became of a message to a bot.
pub(crate) struct Told {
    /// The session it was typed in; none while it is held.
    session: Option<String>,
    /// `paused` or `hook`, while it waits.
    waiting: Value,
    pub warning: Option<String>,
}

impl Told {
    /// As a command says it: where it went `as` what, and what it waits for.
    pub(crate) fn data(&self, kind: &str) -> Value {
        let mut data = json!({"as": kind, "session": self.session});
        if self.waiting.is_string() {
            data["waiting"] = self.waiting.clone();
        }
        data
    }
}

/// `text` given to `bot` in its separate chat `chat`, else its Home; held for there while it is paused.
pub(crate) fn tell(
    call: &Call,
    bot: &Value,
    chat: Option<&str>,
    text: &str,
    flags: send::Flags,
) -> Result<Told, Failure> {
    if let Some(held) = held::hold(call, bot, chat, text, &flags)? {
        return Ok(Told {
            session: None,
            waiting: held["waiting"].clone(),
            warning: None,
        });
    }
    let name = bot["name"].as_str().unwrap_or_default();
    let asked = asked_in(call, name, chat, text, flags)?;
    let waiting = asked.sent.result.get("waiting").cloned();
    Ok(Told {
        session: Some(asked.session),
        waiting: waiting.unwrap_or_default(),
        warning: asked.sent.warning,
    })
}

/// `text` typed into `home`, as `taking_input` gave it.
pub(crate) fn typed(
    call: &Call,
    home: Home,
    text: &str,
    flags: send::Flags,
) -> Result<Asked, Failure> {
    let id = id_of(&home.record);
    let at = crate::shared::state::now_iso();
    let sent = send::sent_with(call, &id, text, None, flags)
        .ok_or_else(|| Failure::internal(format!("could not send to session {id}")))?;
    let mut sent = match sent {
        Ok(sent) => sent,
        Err(send::Refused::Failed(failure)) => return Err(failure),
    };
    sent.warning = join_warnings(home.warning, sent.warning);
    Ok(Asked {
        session: id,
        how: home.how,
        at,
        sent,
    })
}
