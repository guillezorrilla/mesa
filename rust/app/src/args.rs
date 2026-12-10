//! node:util `parseArgs` as far as the CLI relies on it: long options, `--name=value`, `--` and
//! positionals. A short option, an ambiguous value or anything strict mode rejects is `None`:
//! the caller hands the call to the original rather than copy Node's messages.

#[derive(Default)]
pub struct Parsed {
    pub positionals: Vec<String>,
    /// Each option as given, in order: its name and, for a string option, its value.
    given: Vec<(String, Option<String>)>,
}

impl Parsed {
    pub fn given(&self, name: &str) -> bool {
        self.given.iter().any(|(g, _)| g == name)
    }

    /// The name of every option given.
    pub fn names(&self) -> Vec<&str> {
        self.given.iter().map(|(g, _)| g.as_str()).collect()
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
/// an unknown one, which strict mode rejects and loose mode reads as a boolean.
pub fn parse(
    args: &[String],
    option: &dyn Fn(&str) -> Option<bool>,
    strict: bool,
) -> Option<Parsed> {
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
                return None;
            }
            let mut value = None;
            match option(name) {
                Some(true) => {
                    // Node takes the next word even when it starts with "-"; strict mode then calls
                    // it ambiguous. Either way the original says what happens.
                    value = match inline {
                        Some(v) => Some(v.to_owned()),
                        None => match rest.next() {
                            Some(v) if !v.starts_with('-') => Some(v.clone()),
                            _ => return None,
                        },
                    };
                }
                Some(false) if strict && inline.is_some() => return None,
                None if strict => return None,
                _ => {}
            }
            out.given.push((name.to_owned(), value));
        } else if arg.starts_with('-') && arg != "-" {
            return None;
        } else {
            out.positionals.push(arg.clone());
        }
    }
    Some(out)
}
