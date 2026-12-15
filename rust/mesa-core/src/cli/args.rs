//! node:util `parseArgs` as far as the CLI relies on it: long options, `--name=value`, `--` and
//! positionals. A short option, an ambiguous value or anything strict mode rejects is `None`:
//! the caller hands the call to the original rather than copy Node's messages.

#[derive(Default, Clone)]
pub struct Parsed {
    pub positionals: Vec<String>,
    /// Each option as given, in order: its name and, for a string option, its value.
    given: Vec<(String, Option<String>)>,
}

impl Parsed {
    /// Options given in code, as a command that runs another builds its call.
    pub fn of(given: Vec<(String, Option<String>)>) -> Parsed {
        Parsed {
            positionals: Vec::new(),
            given,
        }
    }

    /// The options with `name` given as `value` too: one a caller in this process sets that no flag
    /// carries (a phone send's `via`).
    pub fn with(mut self, name: &str, value: &str) -> Parsed {
        self.given.push((name.into(), Some(value.into())));
        self
    }

    pub fn given(&self, name: &str) -> bool {
        self.given.iter().any(|(g, _)| g == name)
    }

    /// Every value a `multiple` string option was given, in order.
    pub fn values(&self, name: &str) -> Vec<&str> {
        self.given
            .iter()
            .filter(|(g, _)| g == name)
            .filter_map(|(_, v)| v.as_deref())
            .collect()
    }

    /// A string option's value: the last one given, as parseArgs keeps it.
    pub fn value(&self, name: &str) -> Option<&str> {
        self.given
            .iter()
            .rev()
            .find(|(g, _)| g == name)
            .and_then(|(_, v)| v.as_deref())
    }
}

/// `option(name)`: `Some(true)` for a string option, `Some(false)` for a boolean one, `None` for
/// an unknown one, which strict mode rejects and loose mode reads as a boolean. `Err(Some)` is
/// parseArgs' own refusal of an unknown option (no option has a short name, so a `-x` is one);
/// `Err(None)` a case the original reports.
pub fn parse(
    args: &[String],
    option: &dyn Fn(&str) -> Option<bool>,
    strict: bool,
) -> Result<Parsed, Option<String>> {
    let mut out = Parsed::default();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if arg == "--" {
            out.positionals.extend(rest.cloned());
            break;
        }
        if let Some(long) = arg.strip_prefix("--") {
            let (name, inline) = match long.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (long, None),
            };
            if name.is_empty() {
                return Err(None);
            }
            let mut value = None;
            match option(name) {
                Some(true) => {
                    // Node takes the next word even when it starts with "-" (isOptionLikeValue);
                    // strict mode then calls it ambiguous, or the value missing.
                    let like = |v: &str| v.len() > 1 && v.starts_with('-');
                    value = match inline {
                        Some(v) => Some(v.to_owned()),
                        None => match rest.next() {
                            Some(v) if !like(v) => Some(v.clone()),
                            Some(_) if strict => {
                                return Err(Some(format!(
                                    "Option '--{name}' argument is ambiguous.\nDid you forget to specify the option argument for '--{name}'?\nTo specify an option argument starting with a dash use '--{name}=-XYZ'."
                                )));
                            }
                            None if strict => {
                                return Err(Some(format!(
                                    "Option '--{name} <value>' argument missing"
                                )));
                            }
                            _ => return Err(None),
                        },
                    };
                }
                Some(false) if strict && inline.is_some() => return Err(None),
                None if strict => return Err(Some(unknown(&format!("--{name}")))),
                _ => {}
            }
            out.given.push((name.to_owned(), value));
        } else if let Some(group) = arg.strip_prefix('-').filter(|g| !g.is_empty()) {
            // A short group: each letter its own option, all unknown; loose mode reads them as
            // booleans, which no command looks at.
            if strict {
                let first = group.chars().next().unwrap_or_default();
                return Err(Some(unknown(&format!("-{first}"))));
            }
        } else {
            out.positionals.push(arg.clone());
        }
    }
    Ok(out)
}

/// ERR_PARSE_ARGS_UNKNOWN_OPTION's message with positionals allowed (its closing quote is Node's
/// own omission).
fn unknown(option: &str) -> String {
    let quoted = serde_json::to_string(option).unwrap_or_default();
    format!(
        "Unknown option '{option}'. To specify a positional argument starting with a '-', place it at the end of the command after '--', as in '-- {quoted}"
    )
}
