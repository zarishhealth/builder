//! RFC 9457 problem details (BLUEPRINT.md 7.4).

use serde_json::Value;

use crate::finding::{Finding, from_problems};
use crate::http::Response;
use crate::identifiers::personal_data_in_uri;

/// Problem-type slugs in BLUEPRINT.md 7.4.
pub const KNOWN_SLUGS: [&str; 10] = [
    "validation-failed",
    "malformed-request",
    "unauthenticated",
    "forbidden",
    "not-found",
    "version-conflict",
    "sync-conflict",
    "rate-limited",
    "unsupported-protocol-version",
    "internal-error",
];

/// Validate an error response. `type_prefix` is `https://zarishhealth.github.io/docs/problems/`.
pub fn validate(label: &str, resp: &Response, expected_status: u16, type_prefix: &str) -> Vec<Finding> {
    let id = "PROBLEM-DETAILS";
    let mut problems: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    if resp.status != expected_status {
        problems.push(format!("{label}: expected HTTP {expected_status}, got {}", resp.status));
    }
    if resp.media_type().as_deref() != Some("application/problem+json") {
        problems.push(format!(
            "{label}: Content-Type must be application/problem+json, got {:?}",
            resp.header("content-type")
        ));
    }
    match resp.json() {
        Err(e) => problems.push(format!("{label}: body is not JSON: {e}")),
        Ok(Value::Object(doc)) => {
            match doc.get("type").and_then(Value::as_str) {
                None => problems.push(format!("{label}: `type` is missing")),
                Some(t) if !t.starts_with(type_prefix) => {
                    problems.push(format!("{label}: `type` must start with {type_prefix}, got {t}"));
                }
                Some(t) => {
                    let slug = &t[type_prefix.len()..];
                    if !KNOWN_SLUGS.contains(&slug) {
                        warnings.push(format!("{label}: problem type `{slug}` is not in BLUEPRINT 7.4"));
                    }
                }
            }
            if doc.get("title").and_then(Value::as_str).is_none_or(str::is_empty) {
                problems.push(format!("{label}: `title` is missing or empty"));
            }
            match doc.get("status").and_then(Value::as_u64) {
                Some(s) if s == u64::from(resp.status) => {}
                Some(s) => problems.push(format!(
                    "{label}: `status` {s} differs from HTTP status {}",
                    resp.status
                )),
                None => problems.push(format!("{label}: `status` is missing")),
            }
            if let Some(i) = doc.get("instance")
                && !i
                    .as_str()
                    .is_some_and(|s| s.starts_with("urn:uuid:") || s.starts_with('/') || s.contains(':'))
            {
                problems.push(format!("{label}: `instance` must be a URI reference"));
            }
            if let Some(errors) = doc.get("errors").and_then(Value::as_array) {
                for e in errors {
                    if let Some(p) = e.get("pointer").and_then(Value::as_str)
                        && !p.is_empty()
                        && !p.starts_with('/')
                    {
                        problems.push(format!("{label}: error pointer `{p}` is not a JSON Pointer"));
                    }
                }
            }
            // `detail` and `errors` must not echo personal data.
            for key in ["detail", "errors"] {
                if let Some(v) = doc.get(key) {
                    let text = v.to_string();
                    if let Some(why) = personal_data_in_uri(&format!("/{}", text.replace('"', ""))) {
                        problems.push(format!("{label}: `{key}` may echo personal data ({why})"));
                    }
                }
            }
        }
        Ok(_) => problems.push(format!("{label}: body is not a JSON object")),
    }
    match expected_status {
        401 if resp.header("www-authenticate").is_none() => {
            problems.push(format!("{label}: 401 needs a WWW-Authenticate header"));
        }
        429 if resp.header("retry-after").is_none() => {
            problems.push(format!("{label}: 429 needs a Retry-After header"));
        }
        _ => {}
    }

    let mut out = from_problems(id, &format!("{label}: valid problem details"), problems);
    out.extend(warnings.into_iter().map(|w| Finding::warn(id, w)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Status;
    use serde_json::json;

    const PREFIX: &str = "https://zarishhealth.github.io/docs/problems/";

    fn good(status: u16, slug: &str) -> Response {
        Response::new(status).with_json(
            "application/problem+json",
            &json!({
                "type": format!("{PREFIX}{slug}"),
                "title": "Title",
                "status": status,
                "detail": "One or more fields are invalid.",
                "instance": "urn:uuid:0192f4a8-7b3c-7d1e-9a2b-3c4d5e6f7a8b",
                "errors": [{ "pointer": "/birthDate", "code": "invalid-date" }]
            }),
        )
    }

    fn statuses(f: &[Finding]) -> Vec<Status> {
        f.iter().map(|f| f.status).collect()
    }

    #[test]
    fn blueprint_example_passes() {
        let f = validate("t", &good(422, "validation-failed"), 422, PREFIX);
        assert_eq!(statuses(&f), [Status::Pass], "{f:?}");
    }

    #[test]
    fn wrong_media_type_and_status_mismatch() {
        let r = Response::new(404).with_json(
            "application/json",
            &json!({"type": format!("{PREFIX}not-found"), "title": "x", "status": 500}),
        );
        let f = validate("t", &r, 404, PREFIX);
        assert!(f.iter().any(|f| f.detail.contains("application/problem+json")));
        assert!(f.iter().any(|f| f.detail.contains("differs from HTTP status")));
    }

    #[test]
    fn type_outside_prefix_and_unknown_slug() {
        let r = Response::new(404).with_json(
            "application/problem+json",
            &json!({"type": "about:blank", "title": "x", "status": 404}),
        );
        assert!(validate("t", &r, 404, PREFIX).iter().any(|f| f.status == Status::Fail));
        let r = good(404, "made-up-slug");
        let f = validate("t", &r, 404, PREFIX);
        assert!(f.iter().any(|f| f.status == Status::Warn));
    }

    #[test]
    fn personal_data_in_detail_is_a_failure() {
        let r = Response::new(422).with_json(
            "application/problem+json",
            &json!({"type": format!("{PREFIX}validation-failed"), "title": "x", "status": 422, "detail": "Patient 19900101010112345 is invalid"}),
        );
        assert!(
            validate("t", &r, 422, PREFIX)
                .iter()
                .any(|f| f.detail.contains("personal data"))
        );
    }

    #[test]
    fn required_headers_for_401_and_429() {
        let r = good(401, "unauthenticated");
        assert!(
            validate("t", &r, 401, PREFIX)
                .iter()
                .any(|f| f.detail.contains("WWW-Authenticate"))
        );
        let r = good(401, "unauthenticated").with_header("WWW-Authenticate", "Bearer");
        assert_eq!(statuses(&validate("t", &r, 401, PREFIX)), [Status::Pass]);
        let r = good(429, "rate-limited");
        assert!(
            validate("t", &r, 429, PREFIX)
                .iter()
                .any(|f| f.detail.contains("Retry-After"))
        );
    }

    #[test]
    fn non_json_body() {
        let r = Response::new(500)
            .with_header("content-type", "application/problem+json")
            .with_body("oops");
        assert!(
            validate("t", &r, 500, PREFIX)
                .iter()
                .any(|f| f.detail.contains("not JSON"))
        );
    }

    #[test]
    fn every_blueprint_slug_is_known() {
        assert_eq!(KNOWN_SLUGS.len(), 10);
    }
}
