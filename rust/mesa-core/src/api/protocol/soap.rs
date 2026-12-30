//! SOAP 1.1 envelopes. Inspect only the direct Body and Fault, never resolve a DTD.
use quick_xml::{
    NsReader,
    events::Event,
    name::{Namespace, ResolveResult},
};

pub(super) fn fault(xml: &str) -> Result<bool, &'static str> {
    const NS: &str = "http://schemas.xmlsoap.org/soap/envelope/";
    const INVALID: &str = "Expected a SOAP 1.1 Envelope with one Body and no DTD.";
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
                let soap = ns == ResolveResult::Bound(Namespace(NS));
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
