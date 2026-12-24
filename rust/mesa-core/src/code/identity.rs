//! The name and email git on this machine puts on a commit, where a project has none of its own.

use serde_json::{Value, json};

use crate::cli::output::Failure;

pub fn read() -> Value {
    let home = crate::profile::context::home();
    let of = |key: &str| {
        let said = crate::git::command::git(&home, &["config", "--get", key])?.ok()?;
        Some(said.trim().to_owned()).filter(|said| !said.is_empty())
    };
    json!({"name": of("user.name"), "email": of("user.email")})
}

/// One line that git takes as it is.
fn plain(what: &str, value: &str) -> Result<(), Failure> {
    let ok = !value.trim().is_empty()
        && value.len() <= 200
        && !value.trim().starts_with('-')
        && !value
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>'));
    ok.then_some(()).ok_or_else(|| {
        Failure::usage(format!(
            "{what} is one line, with no < or > and no - before it, of at most 200 characters"
        ))
    })
}

pub fn set(name: Option<&str>, email: Option<&str>) -> Result<(), Failure> {
    let given = [
        ("user.name", "a name", name),
        ("user.email", "an email", email),
    ];
    let given = given.map(|(key, what, value)| value.map(|value| (key, what, value)));
    let given: Vec<_> = given.into_iter().flatten().collect();
    if given.is_empty() {
        return Err(Failure::usage("give --name, --email or both"));
    }
    for (_, what, value) in &given {
        plain(what, value)?;
    }
    let home = crate::profile::context::home();
    for (key, _, value) in given {
        let args = ["config", "--global", key, value.trim()];
        if !matches!(crate::git::command::git(&home, &args), Some(Ok(_))) {
            return Err(Failure::internal(
                "git's settings here could not be written",
            ));
        }
    }
    Ok(())
}
