//! node:util `parseArgs` as far as the CLI relies on it: long options, `--name=value`, `--` and
//! positionals. A short option, an ambiguous value or anything strict mode rejects is `None`:
//! the caller hands the call to the original rather than copy Node's messages.

#[derive(Default)]
pub struct Parsed {
    pub positionals: Vec<String>,
    given: Vec<String>,
}

impl Parsed {
    pub fn given(&self, name: &str) -> bool {
        self.given.iter().any(|g| g == name)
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
            match option(name) {
                Some(true) if inline.is_none() => {
                    // Node takes the next word even when it starts with "-"; strict mode then calls
                    // it ambiguous. Either way the original says what happens.
                    if rest.next().is_none_or(|value| value.starts_with('-')) {
                        return None;
                    }
                }
                Some(false) if strict && inline.is_some() => return None,
                None if strict => return None,
                _ => {}
            }
            out.given.push(name.to_owned());
        } else if arg.starts_with('-') && arg != "-" {
            return None;
        } else {
            out.positionals.push(arg.clone());
        }
    }
    Some(out)
}
