//! A response kept beside its request, with what was asked. Private headers and fields stay masked.
use super::{MASK, Pair, Response, store, transport};
use serde::{Deserialize, Serialize};

const MOST: usize = 20;
const LIMIT: usize = 1 << 20;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Example {
    pub id: String,
    pub name: String,
    pub method: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<Pair>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
    pub status: u16,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub response_headers: Vec<Pair>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub response_body: String,
}

fn mask(headers: Vec<Pair>, body: String) -> (Vec<Pair>, String) {
    let masked = transport::masked(Response {
        status: 200,
        elapsed_ms: 0,
        bytes: body.len(),
        headers,
        body,
        outcomes: vec![],
        exchange: None,
    });
    (masked.headers, masked.body)
}

impl Example {
    /// As it may be stored.
    pub(super) fn masked(mut self) -> Self {
        (self.headers, self.body) = mask(self.headers, self.body);
        (self.response_headers, self.response_body) =
            mask(self.response_headers, self.response_body);
        self
    }

    fn size(&self) -> usize {
        let headers = self.headers.iter().chain(&self.response_headers);
        self.url.len()
            + self.body.len()
            + self.response_body.len()
            + headers.map(|h| h.key.len() + h.value.len()).sum::<usize>()
    }

    pub(super) fn fits(&self) -> bool {
        self.size() <= LIMIT
    }

    fn validate(&self) -> Result<(), &'static str> {
        if self.id.is_empty() || self.name.trim().is_empty() || !super::model::token(&self.method) {
            return Err("Give each example a name and a valid method.");
        }
        if !(100..=599).contains(&self.status) || !self.fits() {
            return Err("Use an example status from 100 to 599 and up to 1 MiB of content.");
        }
        let private = |row: &Pair| {
            store::credential_header(&row.key, &row.description)
                && !row.value.is_empty()
                && row.value != MASK
                // A masked Set-Cookie still names its cookie.
                && row.value.split_once('=').is_none_or(|(_, value)| value != MASK)
                && !store::placeholder(&row.value)
        };
        let known = self.clone().masked();
        if self
            .headers
            .iter()
            .chain(&self.response_headers)
            .any(private)
            || known.body != self.body
            || known.response_body != self.response_body
        {
            return Err("Mask credentials before saving an example.");
        }
        Ok(())
    }
}

pub(super) fn validate(examples: &[Example]) -> Result<(), String> {
    if examples.len() > MOST {
        return Err("Keep up to 20 examples per request.".into());
    }
    valid(examples)
}

pub(super) fn valid(examples: &[Example]) -> Result<(), String> {
    examples
        .iter()
        .try_for_each(|example| example.validate().map_err(Into::into))
}
