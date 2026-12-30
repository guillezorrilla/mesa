//! Optional composition state. Only the current URL, headers and body go on the wire.
use super::Pair;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EncodedPair {
    pub part: String,
    pub description: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Preset {
    Headers {
        name: String,
        rows: Vec<Pair>,
    },
    Params {
        name: String,
        rows: Vec<EncodedPair>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub key: String,
    pub value: String,
    pub enabled: bool,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    None,
    Raw,
    FormData,
    #[serde(rename = "x-www-form-urlencoded")]
    Form,
    Binary,
    #[serde(rename = "GraphQL")]
    GraphQl,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Format {
    Json,
    #[serde(rename = "Text")]
    Text,
    #[serde(rename = "JavaScript")]
    JavaScript,
    Html,
    Xml,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyDraft {
    pub mode: Mode,
    pub format: Format,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form: Option<Vec<EncodedPair>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multipart: Option<Vec<Part>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variables: Option<String>,
}

impl BodyDraft {
    pub(super) fn requires_files(&self) -> bool {
        matches!(self.mode, Mode::FormData | Mode::Binary)
    }
}
