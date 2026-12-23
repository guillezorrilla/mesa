//! How each kind of collector takes a batch over HTTPS: its address, how it knows the token, and the
//! body. The line itself is always whole in it, byte for byte, so its hash can be checked there.
//! None was tried against the vendor's own service (docs/audit-log.md).

use serde_json::{Value, json};

use crate::shared::formats::js_json::compact;

#[derive(Clone, Copy, PartialEq)]
pub enum Form {
    /// The lines as they are.
    Lines,
    /// Splunk's HTTP Event Collector.
    Splunk,
    /// Datadog's log intake, version 2.
    Datadog,
}

impl Form {
    pub fn of(kind: Option<&str>) -> Option<Form> {
        match kind {
            None | Some("https") => Some(Form::Lines),
            Some("splunk") => Some(Form::Splunk),
            Some("datadog") => Some(Form::Datadog),
            _ => None,
        }
    }

    pub fn kind(self) -> &'static str {
        match self {
            Form::Lines => "https",
            Form::Splunk => "splunk",
            Form::Datadog => "datadog",
        }
    }

    /// `url`, with the vendor's own path when it names only a host.
    pub fn address(self, url: &str) -> String {
        let path = match self {
            Form::Lines => return url.to_owned(),
            Form::Splunk => "/services/collector/event",
            Form::Datadog => "/api/v2/logs",
        };
        let host = url.trim_end_matches('/');
        match host.matches('/').count() {
            2 => format!("{host}{path}"),
            _ => url.to_owned(),
        }
    }

    pub fn token(self, token: &str) -> (&'static str, String) {
        match self {
            Form::Lines => ("authorization", format!("Bearer {token}")),
            Form::Splunk => ("authorization", format!("Splunk {token}")),
            Form::Datadog => ("dd-api-key", token.to_owned()),
        }
    }

    /// Splunk's documents do not say that its collector unpacks a body.
    pub fn packed(self) -> bool {
        self != Form::Splunk
    }

    pub fn content_type(self) -> &'static str {
        match self {
            Form::Lines => "application/x-ndjson",
            _ => "application/json",
        }
    }

    /// `text`, one line after another, as this kind takes them.
    pub fn body(self, text: &str) -> String {
        if self == Form::Lines {
            return text.to_owned();
        }
        let lines = text.lines().map(|line| self.wrapped(line));
        match self {
            // One JSON object after another, which every version takes.
            Form::Splunk => lines.collect::<Vec<_>>().join("\n"),
            _ => format!("[{}]", lines.collect::<Vec<_>>().join(",")),
        }
    }

    fn wrapped(self, line: &str) -> String {
        let read: Value = serde_json::from_str(line).unwrap_or_default();
        let at = read["at"]
            .as_str()
            .and_then(crate::shared::formats::schema::iso_ms);
        compact(&match self {
            Form::Splunk => {
                json!({"time": at.unwrap_or_default() as f64 / 1000.0, "host": read["mac"],
                "source": "mesa", "sourcetype": "mesa:audit", "event": line})
            }
            // With no time of its own: the intake refuses one over 18 hours old.
            _ => {
                json!({"ddsource": "mesa", "service": "mesa", "hostname": read["mac"], "message": line})
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Form;

    #[test]
    fn a_host_alone_gets_the_vendors_path_and_an_address_stays() {
        let splunk = |url| Form::Splunk.address(url);
        let whole = "https://hec.cove.example:8088/services/collector/event";
        assert_eq!(splunk("https://hec.cove.example:8088"), whole);
        assert_eq!(splunk("https://hec.cove.example:8088/"), whole);
        assert_eq!(
            splunk("https://hec.cove.example/x/raw"),
            "https://hec.cove.example/x/raw"
        );
        assert_eq!(
            Form::Datadog.address("https://http-intake.logs.datadoghq.eu"),
            "https://http-intake.logs.datadoghq.eu/api/v2/logs"
        );
        assert_eq!(
            Form::Lines.address("https://log.cove.example/"),
            "https://log.cove.example/"
        );
    }
}
