//! doc/directives.ts: %YAML and %TAG directives, and resolving a tag's name.

#![forbid(unsafe_code)]

#[derive(Clone, Debug)]
pub struct Directives {
    /// The directives-end marker `---`; `None` when the document did not say.
    pub doc_start: Option<bool>,
    pub doc_end: bool,
    pub explicit: bool,
    pub version: String,
    /// Handles and their prefixes, in the order JS keeps an object's keys.
    pub tags: Vec<(String, String)>,
    at_next_document: bool,
}

fn default_tags() -> Vec<(String, String)> {
    vec![("!!".into(), "tag:yaml.org,2002:".into())]
}

impl Default for Directives {
    fn default() -> Directives {
        Directives {
            doc_start: None,
            doc_end: false,
            explicit: false,
            version: "1.2".into(),
            tags: default_tags(),
            at_next_document: false,
        }
    }
}

/// `String.prototype.trim`'s white space and line terminators.
pub fn is_js_space(ch: char) -> bool {
    matches!(
        ch,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

impl Directives {
    /// `atDocument()`: the directives for the next document, and the stream's state after it.
    pub fn at_document(&mut self) -> Directives {
        let res = Directives {
            explicit: self.explicit,
            version: self.version.clone(),
            tags: self.tags.clone(),
            ..Directives::default()
        };
        match self.version.as_str() {
            "1.1" => self.at_next_document = true,
            "1.2" => {
                self.at_next_document = false;
                self.explicit = false;
                self.version = "1.2".into();
                self.tags = default_tags();
            }
            _ => {}
        }
        res
    }

    /// `add(line, onError)`: `on_error(offset, message, warning)`.
    pub fn add(&mut self, line: &str, mut on_error: impl FnMut(usize, String, bool)) -> bool {
        if self.at_next_document {
            self.explicit = false;
            self.version = "1.1".into();
            self.tags = default_tags();
            self.at_next_document = false;
        }
        let parts: Vec<&str> = line
            .trim_matches(is_js_space)
            .split([' ', '\t'])
            .filter(|p| !p.is_empty())
            .collect();
        let (name, parts) = (
            parts.first().copied().unwrap_or(""),
            parts.get(1..).unwrap_or(&[]),
        );
        match name {
            "%TAG" => {
                if parts.len() != 2 {
                    on_error(
                        0,
                        "%TAG directive should contain exactly two parts".into(),
                        false,
                    );
                    if parts.len() < 2 {
                        return false;
                    }
                }
                let (handle, prefix) = (parts[0].to_string(), parts[1].to_string());
                match self.tags.iter_mut().find(|(h, _)| *h == handle) {
                    Some(slot) => slot.1 = prefix,
                    None => self.tags.push((handle, prefix)),
                }
                true
            }
            "%YAML" => {
                self.explicit = true;
                if parts.len() != 1 {
                    on_error(
                        0,
                        "%YAML directive should contain exactly one part".into(),
                        false,
                    );
                    return false;
                }
                let version = parts[0];
                if version == "1.1" || version == "1.2" {
                    self.version = version.into();
                    true
                } else {
                    let valid = version.split_once('.').is_some_and(|(a, b)| {
                        !a.is_empty()
                            && !b.is_empty()
                            && a.bytes().all(|x| x.is_ascii_digit())
                            && b.bytes().all(|x| x.is_ascii_digit())
                    });
                    on_error(6, format!("Unsupported YAML version {version}"), valid);
                    false
                }
            }
            _ => {
                on_error(0, format!("Unknown directive {name}"), true);
                false
            }
        }
    }

    /// `tagName(source, onError)`: the full tag, or `None` when it cannot be resolved.
    pub fn tag_name(&self, source: &str, mut on_error: impl FnMut(String)) -> Option<String> {
        if source == "!" {
            return Some("!".into());
        }
        if !source.starts_with('!') {
            on_error(format!("Not a valid tag: {source}"));
            return None;
        }
        if let Some(rest) = source.strip_prefix("!<") {
            let verbatim = slice_minus_one(rest);
            if verbatim == "!" || verbatim == "!!" {
                on_error(format!(
                    "Verbatim tags aren't resolved, so {source} is invalid."
                ));
                return None;
            }
            if !source.ends_with('>') {
                on_error("Verbatim tags must end with a >".into());
            }
            return Some(verbatim.to_string());
        }
        let cut = source.rfind('!').map_or(0, |i| i + 1);
        let (handle, suffix) = (&source[..cut], &source[cut..]);
        if suffix.is_empty() {
            on_error(format!("The {source} tag has no suffix"));
        }
        if let Some((_, prefix)) = self.tags.iter().find(|(h, p)| h == handle && !p.is_empty()) {
            return match decode_uri_component(suffix) {
                Some(s) => Some(format!("{prefix}{s}")),
                None => {
                    on_error("URIError: URI malformed".into());
                    None
                }
            };
        }
        if handle == "!" {
            return Some(source.to_string());
        }
        on_error(format!("Could not resolve tag: {source}"));
        None
    }
}

/// `s.slice(0, -1)` on a JS string.
fn slice_minus_one(s: &str) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    String::from_utf16_lossy(&units[..units.len().saturating_sub(1)])
}

/// `decodeURIComponent(s)`; `None` where it throws.
fn decode_uri_component(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}
