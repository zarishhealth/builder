//! `/fhir/metadata`: the CapabilityStatement (BLUEPRINT.md 9).

use serde_json::Value;

use crate::finding::{Finding, from_problems};
use crate::http::{Http, Request};

const ID: &str = "FHIR-CAPABILITY";

/// Validate the body of a CapabilityStatement served by a FHIR server.
pub fn validate_body(doc: &Value) -> Vec<String> {
    let mut problems = Vec::new();
    if doc.get("resourceType").and_then(Value::as_str) != Some("CapabilityStatement") {
        problems.push("`resourceType` must be CapabilityStatement".to_string());
    }
    match doc.get("fhirVersion").and_then(Value::as_str) {
        Some(v) if v.starts_with("5.0.") => {}
        Some(v) => problems.push(format!("`fhirVersion` must be 5.0.x (R5), got {v}")),
        None => problems.push("`fhirVersion` is missing".to_string()),
    }
    let formats: Vec<&str> = doc
        .get("format")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if !formats.iter().any(|f| f.contains("json")) {
        problems.push("`format` must include a JSON media type".to_string());
    }
    let server_rest = doc.get("rest").and_then(Value::as_array).is_some_and(|r| {
        r.iter()
            .any(|e| e.get("mode").and_then(Value::as_str) == Some("server"))
    });
    if !server_rest {
        problems.push("`rest` must contain an entry with mode `server`".to_string());
    }
    if doc.get("status").and_then(Value::as_str).is_none() {
        problems.push("`status` is missing".to_string());
    }
    problems
}

/// GET `{fhir_base}/metadata` and validate status, media type and body.
pub fn check(http: &dyn Http, fhir_base: &str) -> Vec<Finding> {
    let path = format!("{}/metadata", fhir_base.trim_end_matches('/'));
    let resp = match http.send(&Request::get(&path).header("Accept", "application/fhir+json")) {
        Ok(r) => r,
        Err(e) => return vec![Finding::fail(ID, format!("GET {path}: {e}"))],
    };
    if resp.status != 200 {
        return vec![Finding::fail(
            ID,
            format!("GET {path}: expected 200, got {}", resp.status),
        )];
    }
    let mut problems = Vec::new();
    if resp.media_type().as_deref() != Some("application/fhir+json") {
        problems.push(format!(
            "Content-Type must be application/fhir+json, got {:?}",
            resp.header("content-type")
        ));
    }
    match resp.json() {
        Ok(doc) => problems.extend(validate_body(&doc)),
        Err(e) => problems.push(format!("body is not JSON: {e}")),
    }
    from_problems(ID, "CapabilityStatement is valid", problems)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Status;
    use crate::http::Response;
    use crate::testing::MockHttp;
    use serde_json::json;

    fn good() -> Value {
        json!({
            "resourceType": "CapabilityStatement",
            "status": "active",
            "fhirVersion": "5.0.0",
            "format": ["application/fhir+json"],
            "rest": [{"mode": "server"}]
        })
    }

    #[test]
    fn good_statement_passes() {
        let http = MockHttp::new().with_route(
            "GET",
            "/fhir/metadata",
            Response::new(200).with_json("application/fhir+json; fhirVersion=5.0", &good()),
        );
        assert_eq!(check(&http, "/fhir")[0].status, Status::Pass);
    }

    #[test]
    fn r4_and_missing_parts_fail() {
        let bad = json!({"resourceType": "Bundle", "fhirVersion": "4.0.1"});
        assert_eq!(validate_body(&bad).len(), 5);
    }

    #[test]
    fn wrong_media_type_fails() {
        let http = MockHttp::new().with_route(
            "GET",
            "/fhir/metadata",
            Response::new(200).with_json("application/json", &good()),
        );
        assert_eq!(check(&http, "/fhir/")[0].status, Status::Fail);
    }
}
