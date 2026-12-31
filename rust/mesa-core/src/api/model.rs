use super::editor::{BodyDraft, EncodedPair, Preset};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Library {
    pub revision: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub import_undo: Option<super::kept::recovery::Checkpoint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sealed_undo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undo_unavailable: Option<bool>,
    /// The saved secret values could not be read, so their variables are blank.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secrets_unavailable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_workspace: Option<String>,
    pub workspaces: Vec<Workspace>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<Preset>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view: Option<WorkspaceView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defaults: Option<Settings>,
    pub collections: Vec<Collection>,
    pub environments: Vec<Environment>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceView {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_env: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tabs: Option<Vec<String>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Environment {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub postman_id: Option<String>,
    pub name: String,
    pub variables: Vec<Pair>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Collection {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub postman_id: Option<String>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<CollectionSource>,
    pub description: String,
    pub variables: Vec<Pair>,
    pub requests: Vec<Request>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub authorization: Authorization,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<CollectionOrigin>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CollectionOrigin {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checkout: Option<String>,
    pub project: String,
    pub session: String,
    pub file: String,
    pub head: Option<String>,
    /// The generated {{baseUrl}}, to tell a new port from an edited one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    pub owners: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub accepted: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub baselines: std::collections::BTreeMap<String, DraftBaseline>,
}

/// Fingerprints of generated fields only. No extra copy of a saved request or its examples.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DraftBaseline {
    pub(super) body: String,
    pub(super) headers: String,
    pub(super) checks: String,
    pub(super) base: String,
    pub(super) query: String,
    pub(super) keys: std::collections::BTreeSet<String>,
    pub(super) name: String,
    pub(super) folder: String,
    pub(super) method: String,
    pub(super) description: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CollectionSource {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checkout: Option<String>,
    pub project: String,
    pub session: String,
    pub file: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Pair {
    pub key: String,
    pub value: String,
    pub enabled: bool,
    pub description: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub postman_id: Option<String>,
    pub name: String,
    pub folder: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client: Option<super::protocol::Client>,
    pub method: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<EncodedPair>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body_draft: Option<BodyDraft>,
    pub headers: Vec<Pair>,
    pub body: String,
    pub description: String,
    pub settings: Settings,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth: Option<Auth>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<Check>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<super::Example>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub requires_script: bool,
    #[serde(default, skip_serializing_if = "super::RunnerHooks::empty")]
    pub runner_hooks: super::RunnerHooks,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    tag = "kind",
    content = "value",
    deny_unknown_fields
)]
pub enum Check {
    Status(u16),
    /// Codes or classes separated by commas, such as `200, 201` or `2xx`.
    StatusIn(String),
    WithinMs(u32),
    BodyContains(String),
    JsonPointer(String),
    /// Empty `equals` accepts any value.
    Header {
        name: String,
        equals: String,
    },
    HeaderContains {
        name: String,
        contains: String,
    },
    JsonType {
        pointer: String,
        r#type: JsonType,
    },
    /// Text within a string, or one item of an array. `contains` is JSON text too.
    JsonContains {
        pointer: String,
        contains: String,
    },
    /// `equals` is JSON text, so a large ID survives the app's own number type.
    JsonEquals {
        pointer: String,
        equals: String,
    },
    /// A number, or with `length` the size of a list or text.
    JsonCompare {
        pointer: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        length: bool,
        relation: Relation,
        than: f64,
    },
    /// Text that a JavaScript pattern finds something in.
    JsonMatches {
        pointer: String,
        pattern: String,
        #[serde(
            default,
            rename = "ignoreCase",
            skip_serializing_if = "std::ops::Not::not"
        )]
        ignore_case: bool,
    },
    HeaderMatches {
        name: String,
        pattern: String,
        #[serde(
            default,
            rename = "ignoreCase",
            skip_serializing_if = "std::ops::Not::not"
        )]
        ignore_case: bool,
    },
    /// `schema` is the JSON text of a JSON Schema.
    JsonSchema {
        pointer: String,
        schema: String,
    },
    /// Passes when the inner check, read from the same response, does not.
    Not(Box<Check>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Relation {
    Above,
    AtLeast,
    Below,
    AtMost,
    Equal,
}

impl Relation {
    pub(super) fn holds(self, value: f64, than: f64) -> bool {
        match self {
            Self::Above => value > than,
            Self::AtLeast => value >= than,
            Self::Below => value < than,
            Self::AtMost => value <= than,
            Self::Equal => value == than,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Above => "above",
            Self::AtLeast => "at least",
            Self::Below => "below",
            Self::AtMost => "at most",
            Self::Equal => "exactly",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JsonType {
    Object,
    Array,
    String,
    Number,
    Boolean,
    Null,
}

impl JsonType {
    pub(super) fn of(value: &Value) -> Self {
        match value {
            Value::Object(_) => Self::Object,
            Value::Array(_) => Self::Array,
            Value::String(_) => Self::String,
            Value::Number(_) => Self::Number,
            Value::Bool(_) => Self::Boolean,
            Value::Null => Self::Null,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Object => "object",
            Self::Array => "array",
            Self::String => "string",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::Null => "null",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Auth {
    Inherit,
    Blocked,
    #[serde(untagged)]
    Curl(Scheme),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scheme {
    Basic,
    Digest,
    Ntlm,
    AwsSigV4,
    Jwt,
    Oauth1,
    Oauth2,
    Oauth2Pkce,
    Hawk,
    EdgeGrid,
    Asap,
}

pub type Authorization = std::collections::BTreeMap<String, AuthorizationRule>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum AuthorizationRule {
    #[serde(rename = "none")]
    None,
    #[serde(untagged)]
    Header(Pair),
    #[serde(untagged)]
    Curl(Scheme),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Outcome {
    pub label: String,
    pub passed: bool,
    #[serde(default)]
    pub expected: String,
    #[serde(default)]
    pub actual: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Suggestion {
    pub check: Check,
    pub outcome: Outcome,
    /// `contract` or `response`: what proposes it.
    pub from: &'static str,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub timeout_ms: u64,
    pub follow_redirects: bool,
    pub max_redirects: usize,
    pub verify_tls: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_method: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strip_referer: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub compression: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_cache: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub proxy: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private_ca: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub client_cert: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unix_socket: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cookies: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tls: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connect_ms: Option<u64>,
    pub http_version: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            timeout_ms: 30_000,
            follow_redirects: false,
            max_redirects: 10,
            verify_tls: true,
            keep_method: false,
            strip_referer: false,
            compression: false,
            no_cache: false,
            proxy: false,
            private_ca: false,
            client_cert: false,
            unix_socket: false,
            cookies: false,
            tls: None,
            connect_ms: None,
            http_version: "Auto".into(),
        }
    }
}

pub(super) fn openapi_method(method: &str) -> bool {
    matches!(
        method,
        "get" | "post" | "put" | "patch" | "delete" | "head" | "options" | "trace" | "query"
    )
}

/// Keep the fact that an import requires code, never the source.
pub(super) fn scripted(node: &serde_json::Value) -> bool {
    node.get("event")
        .is_some_and(|events| !events.as_array().is_some_and(Vec::is_empty))
        || other_script(node)
}

pub(super) fn other_script(node: &serde_json::Value) -> bool {
    [
        "script",
        "scripts",
        "hooks",
        "events",
        "packages",
        "visualizer",
        "preRequest",
        "postResponse",
    ]
    .iter()
    .any(|key| node.get(key).is_some())
}

pub(super) fn token(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

pub(super) fn valid_checks(checks: &[Check]) -> Result<(), String> {
    if checks.len() > 32 {
        return Err("Use up to 32 tests per request.".into());
    }
    checks.iter().enumerate().try_for_each(|(i, check)| {
        check
            .validate()
            .map_err(|error| format!("Test {}: {error}", i + 1))
    })
}

impl Request {
    pub fn validate(&self) -> Result<(), String> {
        valid_checks(&self.checks)?;
        super::example::validate(&self.examples)?;
        if !self.runner_hooks.valid() {
            return Err("Invalid runner mapping or completion delay.".into());
        }
        if !token(&self.method) {
            return Err("Enter a valid HTTP method.".into());
        }
        self.settings.validate()
    }
}

impl Settings {
    pub(super) fn validate(&self) -> Result<(), String> {
        if !(1..=120_000).contains(&self.timeout_ms) {
            return Err("Set a timeout between 1 and 120000 ms.".into());
        }
        if self.connect_ms.is_some_and(|n| !(1..=120_000).contains(&n)) {
            return Err("Set a connection timeout between 1 and 120000 ms.".into());
        }
        if !matches!(self.tls.as_deref(), None | Some("1.2" | "1.3")) {
            return Err("Choose TLS 1.2 or 1.3.".into());
        }
        if self.max_redirects > 10 {
            return Err("Set at most 10 redirects.".into());
        }
        if !matches!(self.http_version.as_str(), "Auto" | "HTTP/1.1" | "HTTP/2") {
            return Err("Choose Auto, HTTP/1.1 or HTTP/2.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Response {
    pub status: u16,
    pub elapsed_ms: u64,
    pub headers: Vec<Pair>,
    pub body: String,
    pub bytes: usize,
    #[serde(default)]
    pub outcomes: Vec<Outcome>,
    pub exchange: Option<super::transport::Exchange>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReference {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<usize>,
    pub kind: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub postman_id: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Import {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    // Ordered source metadata only. Never retain example bodies, scripts or auth values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resources: Vec<ImportResource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<ImportReference>,
    // Names only. Other files in the same export may provide their values.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub credential_variables: std::collections::BTreeSet<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handoff: Option<super::sharing::Origin>,
    pub collections: Vec<Collection>,
    pub environments: Vec<Environment>,
    pub warnings: Vec<String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub unsupported: std::collections::BTreeMap<String, usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImportResource {
    pub scope: String,
    pub kind: String,
    pub status: String,
}
