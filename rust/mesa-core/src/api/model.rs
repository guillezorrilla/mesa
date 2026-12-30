use super::editor::{BodyDraft, EncodedPair, Preset};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Library {
    pub revision: u64,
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
    pub authorization: std::collections::BTreeMap<String, Pair>,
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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    tag = "kind",
    content = "value",
    deny_unknown_fields
)]
pub enum Check {
    Status(u16),
    WithinMs(u32),
    JsonPointer(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Auth {
    Inherit,
    Blocked,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Outcome {
    pub label: String,
    pub passed: bool,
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
            cookies: false,
            tls: None,
            connect_ms: None,
            http_version: "Auto".into(),
        }
    }
}

pub(super) fn token(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

impl Request {
    pub fn validate(&self) -> Result<(), String> {
        if self.checks.len() > 32 {
            return Err("Use up to 32 tests per request.".into());
        }
        for check in &self.checks {
            check.validate()?;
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
    pub outcomes: Vec<Outcome>,
    pub exchange: Option<super::transport::Exchange>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Import {
    pub collections: Vec<Collection>,
    pub environments: Vec<Environment>,
    pub warnings: Vec<String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub unsupported: std::collections::BTreeMap<String, usize>,
}
