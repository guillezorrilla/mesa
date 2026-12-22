//! The parts of a setup and the answers each takes. What a key is and what it may hold is the Managed
//! config's to say (profile/managed/keys.rs); here is only which step asks for it, what follows from
//! an answer, and the mistakes a person makes, in words for them.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Part {
    Rules,
    Sharing,
    SignIn,
    Record,
    Library,
}

/// "Agents ask before they act", in each agent's own words.
fn ask() -> [(&'static str, Value); 5] {
    [
        ("agents.claude.skipPermissions", json!(false)),
        ("agents.codex.bypass", json!(false)),
        ("agents.codex.approvalPolicy", json!("on-request")),
        ("agents.antigravity.skipPermissions", json!(false)),
        ("agents.antigravity.mode", json!("default")),
    ]
}

/// Whether `settings`, by dotted key, make agents ask.
pub(super) fn asks<'a>(settings: impl Fn(&str) -> Option<&'a Value>) -> bool {
    ask()
        .iter()
        .all(|(key, value)| settings(key) == Some(value))
}

fn wrong(part: Part, field: &str, why: &str) -> Failure {
    Failure::usage(why).with(json!({"part": part.id(), "field": field}))
}

impl Part {
    pub const ALL: [Part; 5] = [
        Part::Rules,
        Part::Sharing,
        Part::SignIn,
        Part::Record,
        Part::Library,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Part::Rules => "rules",
            Part::Sharing => "sharing",
            Part::SignIn => "sign-in",
            Part::Record => "record",
            Part::Library => "library",
        }
    }

    pub fn named(id: &str) -> Result<Part, Failure> {
        let found = Part::ALL.into_iter().find(|part| part.id() == id);
        let all = Part::ALL.map(Part::id).join(", ");
        found.ok_or_else(|| Failure::usage(format!("a part is one of {all}")))
    }

    pub fn title(self) -> &'static str {
        match self {
            Part::Rules => "Rules for agents",
            Part::Sharing => "Sharing",
            Part::SignIn => "Sign-in",
            Part::Record => "Activity record",
            Part::Library => "Shared skills and bots",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Part::Rules => {
                "Choose which agents people can start, and what an agent must ask about."
            }
            Part::Sharing => "Let only your people open shared sessions, or turn sharing off.",
            Part::SignIn => "People sign in with their work account before they use Mesa.",
            Part::Record => {
                "Get a record of which sessions ran and what they cost, never what was said."
            }
            Part::Library => "One library that everyone in the company uses and improves.",
        }
    }

    /// The keys this part's step asks for.
    pub fn keys(self) -> &'static [&'static str] {
        match self {
            Part::Rules => &[
                "agents.allowed",
                "agents.claude.skipPermissions",
                "agents.codex.bypass",
                "agents.codex.approvalPolicy",
                "agents.antigravity.skipPermissions",
                "agents.antigravity.mode",
                "guardrail",
                "phone.pairing",
                "slack.enabled",
                "bots.enabled",
                "feedback",
                "logs.cloud",
            ],
            Part::Sharing => &[
                "sharing.enabled",
                "sharing.audience",
                "sharing.store",
                "sharing.bucket",
            ],
            Part::SignIn => &[
                "signIn.required",
                "signIn.provider",
                "signIn.companies",
                "signIn.issuer",
                "signIn.clientId",
                "signIn.port",
            ],
            Part::Record => &["audit.sink", "audit.profiles"],
            Part::Library => &["library.invitation", "library.profiles"],
        }
    }

    /// The answers of a part just picked; none where a person has to say something first.
    pub fn first(self) -> Option<Map<String, Value>> {
        let given = match self {
            Part::Rules => json!({"ask": true, "guardrail": "strict"}),
            Part::Sharing => json!({"sharing.audience": "company"}),
            _ => return None,
        };
        let mut given = given.as_object().cloned()?;
        follows(self, &mut given);
        Some(given)
    }

    /// `given` as the answers of this part, with what follows from them.
    pub fn answers(
        self,
        call: &Call,
        mut given: Map<String, Value>,
    ) -> Result<Map<String, Value>, Failure> {
        given.retain(|_, value| !value.is_null());
        let text = |v: &mut Value| {
            if let Value::String(text) = v {
                *text = text.trim().to_owned();
            }
        };
        given.values_mut().for_each(text);
        follows(self, &mut given);
        match self {
            Part::Rules => {
                if given.get("agents.allowed") == Some(&json!([])) {
                    return Err(wrong(self, "agents.allowed", "Pick at least one agent."));
                }
            }
            Part::Sharing if given.get("sharing.store") == Some(&json!("own")) => {
                if !given.contains_key("sharing.bucket") {
                    given.insert("sharing.bucket".into(), own_bucket(call)?);
                }
            }
            Part::Sharing => {}
            Part::SignIn => sign_in(&mut given)?,
            Part::Record => record(&given)?,
            Part::Library => {
                if !given.contains_key("library.invitation") {
                    let link = crate::library::command::own_link(call)?;
                    given.insert("library.invitation".into(), json!(link.ok_or_else(|| {
                        wrong(self, "library.invitation", "Make a library first, or paste the invitation of the one you have.")
                    })?));
                }
                let link = given["library.invitation"].as_str().unwrap_or_default();
                crate::library::invitation::Invitation::read(link).map_err(|_| {
                    wrong(
                        self,
                        "library.invitation",
                        "This is not an invitation to a library. It starts with mesa://library.",
                    )
                })?;
            }
        }
        if let Some(other) = given
            .keys()
            .find(|key| !self.keys().contains(&key.as_str()))
        {
            let why = format!("{other} is not one of the answers of {}", self.id());
            return Err(wrong(self, other, &why));
        }
        Ok(given)
    }
}

/// What an answer brings with it, where the person did not say otherwise.
fn follows(part: Part, given: &mut Map<String, Value>) {
    let mut unless = |key: &str, value: Value| {
        given.entry(key).or_insert(value);
    };
    match part {
        Part::Rules => {
            if given.shift_remove("ask") == Some(json!(true)) {
                given.extend(ask().map(|(key, value)| (key.to_owned(), value)));
            }
        }
        Part::Sharing => {}
        Part::SignIn => {
            unless("signIn.required", json!(true));
            unless("signIn.provider", json!("google"));
        }
        // Not everyone's first profile, which has what they did before the company asked.
        Part::Record => {
            unless("audit.profiles", json!(["work"]));
            // Only a name in each Mac's Keychain, so nobody has to think of one.
            if let Some(sink) = given.get_mut("audit.sink").filter(|s| s["url"].is_string())
                && sink["tokenKey"].is_null()
            {
                sink["tokenKey"] = json!("company-record");
            }
        }
        Part::Library => unless("library.profiles", json!(["default"])),
    }
}

/// The bucket this profile shares to, which the company's people will too.
fn own_bucket(call: &Call) -> Result<Value, Failure> {
    let config = crate::profile::config::opened(call)?;
    let mut bucket = config["sharing"]["bucket"].clone();
    let Some(fields) = bucket.as_object_mut() else {
        let why = "Set up your storage first: Settings, Sharing, or mesa share store guide.";
        return Err(wrong(Part::Sharing, "sharing.bucket", why));
    };
    fields.retain(|key, _| {
        ["kind", "endpoint", "bucket", "region", "prefix"].contains(&key.as_str())
    });
    Ok(bucket)
}

fn sign_in(given: &mut Map<String, Value>) -> Result<(), Failure> {
    let wrong = |field: &str, why: &str| Err(wrong(Part::SignIn, field, why));
    let provider = given["signIn.provider"].as_str().unwrap_or_default();
    let set = |key: &str| {
        let text = given.get(key).and_then(Value::as_str);
        text.is_some_and(|text| !text.is_empty())
    };
    if provider == "oidc" {
        if !set("signIn.issuer") {
            return wrong("signIn.issuer", "Type your provider's address.");
        }
        if !set("signIn.clientId") {
            return wrong(
                "signIn.clientId",
                "Type the client id of the app you made there.",
            );
        }
        return Ok(());
    }
    let google = provider == "google";
    let names = given.get("signIn.companies").and_then(Value::as_array);
    let names = names.into_iter().flatten().filter_map(Value::as_str);
    // As people type it: an at sign before it, a capital, a space.
    let names: Vec<String> = names
        .map(|name| name.trim().trim_start_matches('@').to_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    let fits = |name: &String| match google {
        true => name.contains('.') && !name.contains(['@', '/', ':', ' ']),
        false => crate::shared::schema::uuid(name),
    };
    if names.is_empty() || !names.iter().all(fits) {
        return wrong(
            "signIn.companies",
            match google {
                true => "Type your company's domain alone, such as larkfield.com.",
                false => "Type your tenant id. Entra shows it as Directory (tenant) ID.",
            },
        );
    }
    given.insert("signIn.companies".into(), json!(names));
    Ok(())
}

fn record(given: &Map<String, Value>) -> Result<(), Failure> {
    let wrong = |field: &str, why: &str| Err(wrong(Part::Record, field, why));
    let sink = given.get("audit.sink").unwrap_or(&Value::Null);
    if let Some(dir) = sink.get("dir").and_then(Value::as_str) {
        return match dir.starts_with('/') {
            true => Ok(()),
            false => wrong(
                "audit.sink.dir",
                "Choose the folder, such as one on a shared drive.",
            ),
        };
    }
    if let Some(url) = sink.get("url").and_then(Value::as_str) {
        return match url.starts_with("https://") {
            true => Ok(()),
            false => wrong("audit.sink.url", "The address starts with https://."),
        };
    }
    match sink.get("bucket").is_some() {
        true => Ok(()),
        false => wrong("audit.sink", "Say where the record goes."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_a_step_asks_for_is_one_a_managed_config_may_hold() {
        for part in Part::ALL {
            for key in part.keys() {
                assert!(crate::profile::managed::known(key), "{key}");
            }
        }
        for (key, _) in ask() {
            assert!(Part::Rules.keys().contains(&key), "{key}");
        }
    }
}
