//! Source-free operations. Only a dataset key and a redacted response path can supply values.
use super::Check;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct RunnerHooks {
    pub input: Option<Binding>,
    pub output: Option<Binding>,
    /// Further captures of the same response. `output` holds the first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub saves: Vec<Binding>,
    /// Values a pre-request script gives by name, before the request is sent.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<Fixed>,
    /// When a run leaves this request out. One that holds is enough.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skips: Vec<Skip>,
    /// Where a run goes after this request. The last one that holds wins.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub jumps: Vec<Jump>,
    pub wait_ms: u16,
    pub show_status: bool,
    pub blocked: Option<Unsupported>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub name: String,
    pub source: String,
}

/// Always, or by one variable: equal to a text, or without `equals` set at all.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Skip {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equals: Option<String>,
    /// Turn the comparison around.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unless: bool,
}

impl Skip {
    fn valid(&self) -> bool {
        match &self.name {
            None => self.equals.is_none() && !self.unless,
            Some(name) => {
                key(name)
                    && !super::sensitive(name)
                    && self
                        .equals
                        .as_ref()
                        .is_none_or(|v| v.len() <= 256 && !super::credential_text(v))
            }
        }
    }
}

/// The next request by its name or Postman ID. Without one the row ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Jump {
    pub to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Check>,
    /// Turn the comparison around.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unless: bool,
}

impl Jump {
    fn valid(&self) -> bool {
        self.to.as_ref().is_none_or(|to| {
            !to.trim().is_empty()
                && to.len() <= 256
                && !to.chars().any(char::is_control)
                && !super::credential_text(to)
        }) && match &self.when {
            Some(check) => check.validate().is_ok(),
            None => !self.unless,
        }
    }
}

/// A literal, or one generated value such as `{{$guid}}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixed {
    pub name: String,
    pub value: String,
}

impl Fixed {
    fn generator(&self) -> Option<&str> {
        let name = self.value.strip_prefix("{{")?.strip_suffix("}}")?;
        ["$guid", "$timestamp", "$isoTimestamp", "$randomInt"]
            .contains(&name)
            .then_some(name)
    }

    fn valid(&self) -> bool {
        key(&self.name)
            && self.name != "previous"
            && !super::sensitive(&self.name)
            && self.value.len() <= 1024
            && !super::credential_text(&self.value)
            && (!self.value.contains("{{") || self.generator().is_some())
    }

    pub(super) fn made(&self) -> Option<String> {
        self.generator()
            .map_or_else(|| Some(self.value.clone()), super::transport::generated)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Unsupported {
    Script,
    Package,
    Visualizer,
    Completion,
}

impl Unsupported {
    pub fn message(self) -> &'static str {
        match self {
            Self::Script => "Unsupported script or hook",
            Self::Package => {
                "Unavailable package. Only lodash.get, uuid.v4, tv4.validate and the time from moment have a built-in equivalent"
            }
            Self::Visualizer => "Unsupported visualizer. Only the status template is supported",
            Self::Completion => "Unsupported completion. Use done() or setTimeout(done, 0 to 1000)",
        }
    }
}

fn key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        && crate::decisions::guardrail::patterns::secret_in(value.as_bytes()).is_none()
}

pub(super) fn valid_path(path: &str) -> bool {
    path.len() <= 128 && path.split('.').all(key)
}

impl Binding {
    fn valid(&self) -> bool {
        key(&self.name) && valid_path(&self.source)
    }

    /// A run may hold a private capture in memory. A handoff may not even name one.
    pub(super) fn valid_output(&self) -> bool {
        self.valid() && !self.private()
    }

    pub(super) fn private(&self) -> bool {
        super::sensitive(&self.name) || self.source.split('.').any(super::sensitive)
    }
}

impl RunnerHooks {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }

    pub fn valid(&self) -> bool {
        self.wait_ms <= 1000
            && self.input.as_ref().is_none_or(|b| {
                key(&b.name)
                    && key(&b.source)
                    && !super::sensitive(&b.name)
                    && !super::sensitive(&b.source)
                    && b.name != "previous"
            })
            && self.sets.len() <= 16
            && self.sets.iter().all(Fixed::valid)
            && self.skips.len() <= 16
            && self.skips.iter().all(Skip::valid)
            // A mapped column is filled in after the skips are read.
            && !self.input.as_ref().is_some_and(|input| {
                self.skips.iter().any(|skip| skip.name.as_ref() == Some(&input.name))
            })
            && self.jumps.len() <= 16
            && self.jumps.iter().all(Jump::valid)
            && self.saves.len() < 16
            && (self.output.is_some() || self.saves.is_empty())
            && self.captures().all(Binding::valid)
            && self.captures().enumerate().all(|(i, b)| {
                self.captures()
                    .take(i)
                    .all(|earlier| earlier.name != b.name)
            })
    }

    pub fn captures(&self) -> impl Iterator<Item = &Binding> {
        self.output.iter().chain(&self.saves)
    }

    /// The names a later request can read.
    pub(super) fn supplies(&self) -> impl Iterator<Item = &str> {
        let captured = self.captures().map(|binding| binding.name.as_str());
        captured.chain(self.sets.iter().map(|set| set.name.as_str()))
    }
}
