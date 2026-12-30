//! Evaluate saved expectations against the final response. No scripts or shell commands.
use super::{Check, Outcome, Response};

impl Check {
    pub(super) fn validate(&self) -> Result<(), String> {
        match self {
            Self::Status(n) if !(100..=599).contains(n) => {
                Err("Expected status must be 100 to 599.".into())
            }
            Self::WithinMs(0) => Err("Enter a positive response time.".into()),
            Self::JsonPointer(p)
                if !p.starts_with('/')
                    || p.len() > 512
                    || p.split('~')
                        .skip(1)
                        .any(|part| !part.starts_with(['0', '1'])) =>
            {
                Err("Enter a JSON pointer such as /data/0/id.".into())
            }
            _ => Ok(()),
        }
    }
}

pub(super) fn evaluate(checks: &[Check], response: &Response) -> Vec<Outcome> {
    let json = checks
        .iter()
        .any(|c| matches!(c, Check::JsonPointer(_)))
        .then(|| serde_json::from_str::<serde_json::Value>(&response.body).ok())
        .flatten();
    checks
        .iter()
        .map(|check| {
            let (label, passed) = match check {
                Check::Status(code) => (format!("Status equals {code}"), response.status == *code),
                Check::WithinMs(ms) => (
                    format!("Response within {ms} ms"),
                    response.elapsed_ms <= u64::from(*ms),
                ),
                Check::JsonPointer(pointer) => (
                    format!("JSON contains {pointer}"),
                    json.as_ref()
                        .and_then(|body| body.pointer(pointer))
                        .is_some(),
                ),
            };
            Outcome { label, passed }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reports_each_expectation_and_accepts_null_as_present() {
        let response = Response {
            status: 201,
            elapsed_ms: 25,
            headers: vec![],
            body: r#"{"items":[null]}"#.into(),
            bytes: 16,
            outcomes: vec![],
            exchange: None,
        };
        let checks = [
            Check::Status(200),
            Check::WithinMs(25),
            Check::JsonPointer("/items/0".into()),
            Check::JsonPointer("/items/1".into()),
        ];
        let results = evaluate(&checks, &response);
        assert_eq!(
            results.iter().map(|r| r.passed).collect::<Vec<_>>(),
            [false, true, true, false]
        );
        assert!(Check::JsonPointer("/items/~2".into()).validate().is_err());
    }
}
