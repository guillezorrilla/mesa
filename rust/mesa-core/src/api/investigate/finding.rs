//! What an outcome points at, before any code is read.
use serde::Serialize;

use super::Response;

#[derive(Serialize)]
pub struct Finding {
    pub kind: &'static str,
    pub title: String,
    #[serde(skip)]
    pub look: &'static str,
}

pub fn of(response: Option<&Response>, failed: bool) -> Option<Finding> {
    let Some(response) = response else {
        return failed.then(|| Finding {
            kind: "unsent",
            title: "No response arrived".into(),
            look: "Check how the service starts, listens and terminates TLS, and its timeouts.",
        });
    };
    let status = response.status;
    let missed = response.outcomes.iter().filter(|o| !o.passed).count();
    if missed == 0 && !response.outcomes.is_empty() {
        return Some(Finding {
            kind: "expected",
            title: format!("HTTP {status} passed its tests"),
            look: "The result matches the saved tests. Check that they describe what the code intends.",
        });
    }
    let (kind, title, look) = match status {
        400 | 422 => (
            "validation",
            format!("The API refused the input with HTTP {status}"),
            "Compare the request shape with the validator: required fields, types and limits. A refusal the validator intends is a request to correct, not a defect.",
        ),
        401 | 403 => (
            "access",
            format!("Access was refused with HTTP {status}"),
            "Find the authentication and permission checks on this route. Name the credential or scope it needs, never its value.",
        ),
        404 | 405 => (
            "route",
            format!("The route answered HTTP {status}"),
            "Check the registered path, method and prefix, then whether the handler returns this status for a missing record.",
        ),
        500.. => (
            "server",
            format!("The service failed with HTTP {status}"),
            "Follow the handler to the call that can fail with this input and find the missing guard.",
        ),
        400.. => (
            "refused",
            format!("The API answered HTTP {status}"),
            "Find where the code returns this status and the condition that leads there.",
        ),
        _ if missed > 0 => (
            "contract",
            format!(
                "HTTP {status} missed {missed} of {} tests",
                response.outcomes.len()
            ),
            "Compare the response shape with the serializer, schema and tests. A successful status with a wrong field or type can be a backend defect.",
        ),
        _ => return None,
    };
    Some(Finding { kind, title, look })
}
