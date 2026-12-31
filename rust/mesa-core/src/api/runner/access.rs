//! What a run may send privately, and where. A value never follows a request to another origin.
use super::dataset;
use crate::api::{Auth, Pair, Request, SendInput, transport};
use crate::cli::output::Failure;

const PLACEHOLDER: &str = "placeholder";

/// Values supplied on stdin for one confirmed origin. They are neither saved nor reported.
pub(super) struct Access {
    pub once: Vec<Pair>,
    pub connection: transport::Connection,
}

struct Held {
    name: String,
    /// None once the response that should have supplied it did not.
    value: Option<String>,
    /// Only the server that gave a private value may see it again.
    private: bool,
    /// Empty for what no server gave, such as a value the request's own step makes.
    origin: String,
}

#[derive(Default)]
pub(super) struct Captures(Vec<Held>);

pub(super) struct Taken {
    pub name: String,
    pub value: Option<String>,
    pub private: bool,
}

/// The fields a send expands. A note that mentions a variable does not use it.
fn fields(request: &Request) -> String {
    let mut request = request.clone();
    request.description.clear();
    request.name.clear();
    request.body_draft = None;
    request.examples.clear();
    request.params.clear();
    serde_json::to_string(&request).unwrap_or_default()
}

/// Whether the request names the variable in any field that a send expands.
fn uses(request: &str, name: &str) -> bool {
    request
        .split("{{")
        .skip(1)
        .filter_map(|part| part.split_once("}}"))
        .any(|(found, _)| found.trim() == name)
}

/// Whether a send of this request reads the variable.
pub(super) fn needs(request: &Request, name: &str) -> bool {
    uses(&fields(request), name)
}

/// Whether a header that carries a credential takes it from this variable.
fn signs(request: &Request, variables: &[Pair], name: &str) -> bool {
    request.headers.iter().any(|row| {
        uses(&row.value, name)
            && !transport::public_headers(std::slice::from_ref(row), variables.iter())
    })
}

pub(super) fn origin(request: &Request, variables: &[Pair]) -> Option<String> {
    let origin = transport::origin(request, variables).ok()?;
    origin.is_tuple().then(|| origin.ascii_serialization())
}

impl Access {
    /// What a request can resolve before the run: a placeholder stands for each value still to come.
    pub fn known(&self, variables: &[Pair], captured: &[&str]) -> Vec<Pair> {
        let later = captured.iter().copied();
        let private = self.once.iter().map(|v| v.key.trim());
        let stand_ins = later
            .chain(private)
            .map(|name| dataset::variable(name, PLACEHOLDER.into()));
        variables.iter().cloned().chain(stand_ins).collect()
    }

    /// Check before the first request that this one can be sent when its turn comes.
    pub fn preflight(
        &self,
        request: &Request,
        variables: &[Pair],
        captured: &[&str],
        path: &str,
        row: usize,
    ) -> Result<(), Failure> {
        self.confirm(request, variables, captured, path, row)?;
        let actual = origin(request, &self.known(variables, captured)).unwrap_or_default();
        let (previous, named): (Vec<&str>, Vec<&str>) =
            captured.iter().partition(|name| **name == "previous");
        let held = Captures(
            named
                .into_iter()
                .map(|name| Held {
                    name: name.into(),
                    value: Some(PLACEHOLDER.into()),
                    private: true,
                    origin: actual.clone(),
                })
                .collect(),
        );
        let previous = previous
            .first()
            .map(|name| dataset::variable(name, PLACEHOLDER.into()));
        held.send(
            request,
            self,
            variables.to_vec(),
            previous.into_iter().collect(),
        )
        .map_err(str::to_owned)
        .and_then(|(input, _)| transport::ready(&input))
        .map_err(|reason| Failure::usage(format!("{path} - {reason} Row {row}. Nothing sent.")))
    }

    fn confirm(
        &self,
        request: &Request,
        variables: &[Pair],
        captured: &[&str],
        path: &str,
        row: usize,
    ) -> Result<(), Failure> {
        let settings = &request.settings;
        let text = fields(request);
        let named = !transport::public_headers(&request.headers, variables.iter());
        let supplied = self.once.iter().any(|v| uses(&text, v.key.trim()));
        let connected = matches!(request.auth, Some(Auth::Curl(_)))
            || settings.proxy
            || settings.private_ca
            || settings.client_cert
            || settings.unix_socket
            || settings.cookies;
        if !(named || supplied || connected) {
            return Ok(());
        }
        // A captured credential goes back to its own origin only, which the send itself checks.
        let returned = |row: &Pair| {
            transport::public_headers(std::slice::from_ref(row), variables.iter())
                || captured
                    .iter()
                    .any(|name| *name != "previous" && uses(&row.value, name))
        };
        if !supplied && !connected && request.headers.iter().all(returned) {
            return Ok(());
        }
        let confirmed = self.connection.origin.as_deref();
        if confirmed.is_none() {
            return Err(Failure::usage(format!(
                "{path} - Supply connection.origin with the credentials for this run, or use an individual send to confirm authorization, connection settings and credential or unresolved header names in row {row}. Nothing sent."
            )));
        }
        if origin(request, &self.known(variables, captured)).as_deref() != confirmed {
            return Err(Failure::usage(format!(
                "{path} - This request needs private values but goes to an origin that connection.origin does not confirm in row {row}. Nothing sent."
            )));
        }
        Ok(())
    }
}

impl Captures {
    /// Forget what this request is about to supply again.
    pub fn renew(&mut self, request: &Request) {
        for binding in request.runner_hooks.captures() {
            self.keep(Held {
                name: binding.name.clone(),
                value: None,
                private: false,
                origin: String::new(),
            });
        }
    }

    /// Whether a rule leaves this request out. The report would show what a private value is.
    pub fn skips(
        &self,
        request: &Request,
        access: &Access,
        variables: &[Pair],
    ) -> Result<bool, &'static str> {
        const PRIVATE: &str = "A private value cannot skip a request.";
        for rule in &request.runner_hooks.skips {
            let Some(name) = &rule.name else {
                return Ok(true);
            };
            let value = match self.0.iter().find(|held| held.name == *name) {
                Some(held) if held.private => return Err(PRIVATE),
                Some(held) => held.value.as_deref(),
                None if access.once.iter().any(|v| v.key.trim() == name) => return Err(PRIVATE),
                None => variables
                    .iter()
                    .rfind(|v| v.enabled && v.key.trim() == name)
                    .map(|v| v.value.as_str()),
            };
            let holds = match &rule.equals {
                Some(text) => value == Some(text),
                None => value.is_some_and(|v| !v.is_empty()),
            };
            if holds != rule.unless {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn keep(&mut self, held: Held) {
        self.0.retain(|old| old.name != held.name);
        self.0.push(held);
    }

    pub fn store(&mut self, taken: Vec<Taken>, origin: &str) {
        for Taken {
            name,
            value,
            private,
        } in taken
        {
            self.keep(Held {
                name,
                value,
                private,
                origin: origin.into(),
            });
        }
    }

    /// Resolve one send. Public values join `variables`, private ones only the send itself.
    pub fn send(
        &self,
        request: &Request,
        access: &Access,
        mut variables: Vec<Pair>,
        mapped: Vec<Pair>,
    ) -> Result<(SendInput, String), &'static str> {
        let text = fields(request);
        let mut once = vec![];
        let mut only = None;
        let mut made = false;
        let mut names: Vec<String> = mapped.iter().map(|v| v.key.clone()).collect();
        variables.extend(mapped);
        for held in self.0.iter().filter(|held| uses(&text, &held.name)) {
            let value = held.value.clone().ok_or("Missing captured value.")?;
            let pair = dataset::variable(&held.name, value);
            names.push(held.name.clone());
            if held.private || signs(request, &variables, &held.name) {
                let origin = &held.origin;
                if origin.is_empty() {
                    made = true;
                } else if only.replace(origin).is_some_and(|other| other != origin) {
                    return Err("Captured values belong to different origins.");
                }
                once.push(pair);
            } else {
                variables.push(pair);
            }
        }
        // A mapped or captured value can fill a field but must not select the destination.
        let mut known = variables.clone();
        known.extend(once.iter().chain(&access.once).cloned());
        let actual = origin(request, &known).ok_or("Invalid chained request.")?;
        if !names.is_empty() {
            known.extend(
                names
                    .iter()
                    .map(|name| dataset::variable(name, PLACEHOLDER.into())),
            );
            if origin(request, &known).as_ref() != Some(&actual) {
                return Err("Invalid chained request.");
            }
        }
        if only.is_some_and(|origin| *origin != actual) {
            return Err("A captured value belongs to another origin.");
        }
        let mut connection = if access.connection.origin.as_ref() == Some(&actual) {
            let supplied = access.once.iter().filter(|v| uses(&text, v.key.trim()));
            once.splice(0..0, supplied.cloned());
            access.connection.clone()
        } else if only.is_some() || made {
            transport::Connection::to(actual.clone())
        } else {
            Default::default()
        };
        if !matches!(request.auth, Some(Auth::Curl(_))) {
            connection.credentials = None;
        }
        Ok((
            SendInput {
                request: request.clone(),
                variables,
                once,
                authorization: Default::default(),
                connection,
                files: vec![],
                attempt: None,
                describe: false,
                jar: None,
            },
            actual,
        ))
    }
}
