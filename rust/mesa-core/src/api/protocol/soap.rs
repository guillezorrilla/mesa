//! SOAP 1.1 and 1.2 envelopes. Inspect only the direct Body and Fault, never resolve a DTD.
use quick_xml::{
    NsReader,
    events::Event,
    name::{Namespace, ResolveResult},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub enum Version {
    #[default]
    #[serde(rename = "1.1")]
    V11,
    #[serde(rename = "1.2")]
    V12,
}

impl Version {
    pub(super) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

pub(super) fn fault(xml: &str, version: Version) -> Result<bool, &'static str> {
    const INVALID: &str =
        "Expected an Envelope of the chosen SOAP version with one Body and no DTD.";
    let expected = match version {
        Version::V11 => "http://schemas.xmlsoap.org/soap/envelope/",
        Version::V12 => "http://www.w3.org/2003/05/soap-envelope",
    };
    let mut reader = NsReader::from_str(xml);
    reader.config_mut().expand_empty_elements = true;
    let mut depth = 0;
    let mut root = false;
    let mut header = false;
    let mut body = false;
    let mut inside = false;
    let mut fault = false;
    loop {
        let (ns, event) = reader.read_resolved_event().map_err(|_| INVALID)?;
        match event {
            Event::Start(tag) => {
                let soap = ns == ResolveResult::Bound(Namespace(expected));
                let local = tag.local_name();
                match (depth, soap, local.as_ref()) {
                    (0, true, "Envelope") if !root => root = true,
                    (1, true, "Header") if !header && !body => header = true,
                    (1, true, "Body") if !body => {
                        body = true;
                        inside = true;
                    }
                    (0 | 1, _, _) => return Err(INVALID),
                    (2, true, "Fault") if inside => fault = true,
                    _ => (),
                }
                depth += 1;
            }
            Event::End(_) => {
                depth -= 1;
                if depth == 1 {
                    inside = false;
                }
            }
            Event::Text(text) if depth == 0 && !text.trim().is_empty() => return Err(INVALID),
            Event::DocType(_) => return Err(INVALID),
            Event::Eof if depth == 0 && body => return Ok(fault),
            Event::Eof => return Err(INVALID),
            _ => (),
        }
    }
}
