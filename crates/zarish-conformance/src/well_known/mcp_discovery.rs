//! MCP server card discovery.
//!
//! The server-card path is not settled in the MCP project (BLUEPRINT.md 3 and 10.4), so the path is
//! a parameter and an unserved card is reported as `skip`, never as a failure.

use serde_json::Value;

use crate::finding::{Finding, from_problems};
use crate::http::{Http, Request};

const ID: &str = "WK-MCP-CARD";

/// Default path used by the SEP-1649 drafts.
pub const DEFAULT_PATH: &str = "/.well-known/mcp/server-card.json";

/// Rules for the card body that hold in every draft: an object with a non-empty `name` and an
/// absolute http(s) endpoint in `url` or `endpoint`.
pub fn validate_body(doc: &Value) -> Vec<String> {
    let mut problems = Vec::new();
    if !doc.is_object() {
        return vec!["server card must be a JSON object".to_string()];
    }
    if doc.get("name").and_then(Value::as_str).is_none_or(str::is_empty) {
        problems.push("`name` is missing or empty".to_string());
    }
    let endpoint = ["url", "endpoint"]
        .iter()
        .find_map(|k| doc.get(*k).and_then(Value::as_str));
    match endpoint {
        None => problems.push("no `url` or `endpoint`".to_string()),
        Some(e) if url::Url::parse(e).is_err() => problems.push(format!("endpoint is not an absolute URL: {e}")),
        Some(_) => {}
    }
    problems
}

pub fn check(http: &dyn Http, path: &str) -> Vec<Finding> {
    let resp = match http.send(&Request::get(path).header("Accept", "application/json")) {
        Ok(r) => r,
        Err(e) => return vec![Finding::fail(ID, format!("GET {path}: {e}"))],
    };
    if resp.status == 404 {
        return vec![Finding::skip(
            ID,
            format!("{path} is not served (path is not standardised; optional)"),
        )];
    }
    if resp.status != 200 {
        return vec![Finding::fail(
            ID,
            format!("GET {path}: expected 200 or 404, got {}", resp.status),
        )];
    }
    let mut problems = Vec::new();
    if resp.media_type().as_deref() != Some("application/json") {
        problems.push(format!(
            "Content-Type must be application/json, got {:?}",
            resp.header("content-type")
        ));
    }
    match resp.json() {
        Ok(doc) => problems.extend(validate_body(&doc)),
        Err(e) => problems.push(format!("body is not JSON: {e}")),
    }
    from_problems(ID, "server card is well formed", problems)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Status;
    use crate::http::Response;
    use crate::testing::MockHttp;
    use serde_json::json;

    #[test]
    fn missing_card_is_skipped() {
        let http = MockHttp::new().with_route("GET", DEFAULT_PATH, Response::new(404));
        assert_eq!(check(&http, DEFAULT_PATH)[0].status, Status::Skip);
    }

    #[test]
    fn good_card_passes() {
        let body = json!({"name": "io.github.zarishhealth/fhir", "url": "https://api.example.test/mcp"});
        let http = MockHttp::new().with_route(
            "GET",
            DEFAULT_PATH,
            Response::new(200).with_json("application/json", &body),
        );
        assert_eq!(check(&http, DEFAULT_PATH)[0].status, Status::Pass);
    }

    #[test]
    fn bad_card_fails() {
        assert_eq!(validate_body(&json!({"name": ""})).len(), 2);
        assert_eq!(validate_body(&json!([])).len(), 1);
        assert_eq!(validate_body(&json!({"name": "x", "endpoint": "nope"})).len(), 1);
    }
}
