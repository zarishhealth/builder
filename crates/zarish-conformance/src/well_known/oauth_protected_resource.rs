//! RFC 9728: `/.well-known/oauth-protected-resource[/<resource-path>]`.

use serde_json::Value;

use super::{check_endpoint, fetch_json};
use crate::finding::{Finding, from_problems};
use crate::http::Http;

const ID: &str = "WK-OAUTH-PRM";

/// Metadata path for a resource path: `""` -> `/.well-known/oauth-protected-resource`,
/// `"/mcp"` -> `/.well-known/oauth-protected-resource/mcp`.
pub fn metadata_path(resource_path: &str) -> String {
    format!(
        "/.well-known/oauth-protected-resource{}",
        resource_path.trim_end_matches('/')
    )
}

/// `expected_resource` must equal the `resource` value exactly (RFC 9728 section 3.3).
pub fn validate(doc: &Value, expected_resource: &str, allow_http: bool) -> Vec<Finding> {
    let mut problems = Vec::new();
    let mut warnings = Vec::new();

    match doc.get("resource").and_then(Value::as_str) {
        None => problems.push("`resource` is required".to_string()),
        Some(r) => {
            if r != expected_resource {
                problems.push(format!(
                    "`resource` ({r}) must equal the resource identifier ({expected_resource}) exactly"
                ));
            }
            if r.contains('#') {
                problems.push("`resource` must not contain a fragment".to_string());
            }
        }
    }
    match doc.get("authorization_servers").and_then(Value::as_array) {
        Some(a) if !a.is_empty() => {
            for s in a {
                check_endpoint("authorization_servers[]", s, allow_http, &mut problems);
            }
        }
        _ => problems.push("`authorization_servers` must list at least one issuer".to_string()),
    }
    match doc.get("bearer_methods_supported").and_then(Value::as_array) {
        Some(a) => {
            let methods: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
            if methods.iter().any(|m| !["header", "body", "query"].contains(m)) {
                problems.push("`bearer_methods_supported` may only contain header, body or query".to_string());
            }
            if methods.contains(&"query") {
                problems.push("`bearer_methods_supported` must not allow tokens in the query string".to_string());
            }
            if methods.contains(&"body") {
                warnings
                    .push("`bearer_methods_supported` includes `body`; BLUEPRINT 11.1 lists only `header`".to_string());
            }
        }
        None => warnings.push("`bearer_methods_supported` is missing; BLUEPRINT 11.1 expects [\"header\"]".to_string()),
    }
    if doc.get("scopes_supported").is_none() {
        warnings.push("`scopes_supported` is missing".to_string());
    }

    let mut out = from_problems(
        ID,
        &format!("protected resource metadata for {expected_resource} is valid"),
        problems,
    );
    out.extend(warnings.into_iter().map(|w| Finding::warn(ID, w)));
    out
}

/// Fetch the metadata for `resource_path` (e.g. `/mcp`) on `origin`.
pub fn check(http: &dyn Http, origin: &str, resource_path: &str, allow_http: bool) -> Vec<Finding> {
    let path = metadata_path(resource_path);
    match fetch_json(http, ID, &path, &["application/json"]) {
        Ok((_, doc)) => validate(
            &doc,
            &format!(
                "{}{}",
                origin.trim_end_matches('/'),
                resource_path.trim_end_matches('/')
            ),
            allow_http,
        ),
        Err(f) => f,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Status;
    use serde_json::json;

    fn good() -> Value {
        json!({
            "resource": "https://api.example.test/mcp",
            "authorization_servers": ["https://api.example.test"],
            "scopes_supported": ["fhir.read"],
            "bearer_methods_supported": ["header"]
        })
    }

    fn fails(d: &Value) -> Vec<String> {
        validate(d, "https://api.example.test/mcp", false)
            .into_iter()
            .filter(|f| f.status == Status::Fail)
            .map(|f| f.detail)
            .collect()
    }

    #[test]
    fn paths() {
        assert_eq!(metadata_path(""), "/.well-known/oauth-protected-resource");
        assert_eq!(metadata_path("/mcp"), "/.well-known/oauth-protected-resource/mcp");
        assert_eq!(
            metadata_path("/api/v1/"),
            "/.well-known/oauth-protected-resource/api/v1"
        );
    }

    #[test]
    fn good_document_passes() {
        let f = validate(&good(), "https://api.example.test/mcp", false);
        assert_eq!(f.len(), 1, "{f:?}");
    }

    #[test]
    fn resource_must_match_exactly() {
        let mut d = good();
        d["resource"] = json!("https://api.example.test/mcp/");
        assert!(fails(&d).iter().any(|m| m.contains("exactly")));
        d["resource"] = json!("https://api.example.test");
        assert!(!fails(&d).is_empty());
    }

    #[test]
    fn authorization_servers_and_bearer_methods() {
        let mut d = good();
        d["authorization_servers"] = json!([]);
        assert!(fails(&d).iter().any(|m| m.contains("authorization_servers")));
        let mut d = good();
        d["bearer_methods_supported"] = json!(["header", "query"]);
        assert!(fails(&d).iter().any(|m| m.contains("query string")));
        let mut d = good();
        d["bearer_methods_supported"] = json!(["cookie"]);
        assert!(!fails(&d).is_empty());
        let mut d = good();
        d.as_object_mut().expect("object").remove("bearer_methods_supported");
        assert!(
            validate(&d, "https://api.example.test/mcp", false)
                .iter()
                .any(|f| f.status == Status::Warn)
        );
    }
}
