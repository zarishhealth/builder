//! RFC 8414: `/.well-known/oauth-authorization-server`.

use serde_json::Value;

use super::{check_endpoint, fetch_json};
use crate::finding::{Finding, from_problems};
use crate::http::Http;

const ID: &str = "WK-OAUTH-AS";
const PATH: &str = "/.well-known/oauth-authorization-server";

/// `expected_issuer` is the origin the document was fetched from (RFC 8414 section 3.3).
pub fn validate(doc: &Value, expected_issuer: &str, allow_http: bool) -> Vec<Finding> {
    let mut problems = Vec::new();
    let mut warnings = Vec::new();

    match doc.get("issuer").and_then(Value::as_str) {
        None => problems.push("`issuer` is required".to_string()),
        Some(issuer) => {
            if issuer.trim_end_matches('/') != expected_issuer.trim_end_matches('/') || issuer.ends_with('/') {
                problems.push(format!(
                    "`issuer` ({issuer}) must equal the origin it is served from ({expected_issuer}), without a trailing slash"
                ));
            }
            if issuer.contains('?') || issuer.contains('#') {
                problems.push("`issuer` must not contain a query or fragment".to_string());
            }
        }
    }
    for field in [
        "token_endpoint",
        "authorization_endpoint",
        "jwks_uri",
        "registration_endpoint",
        "revocation_endpoint",
    ] {
        match doc.get(field) {
            Some(v) => check_endpoint(field, v, allow_http, &mut problems),
            None if field == "token_endpoint" || field == "authorization_endpoint" => {
                problems.push(format!("`{field}` is required for the authorization code flow"));
            }
            None => {}
        }
    }
    match doc.get("response_types_supported").and_then(Value::as_array) {
        Some(a) if !a.is_empty() => {}
        _ => problems.push("`response_types_supported` is required".to_string()),
    }
    let methods = doc
        .get("code_challenge_methods_supported")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>())
        .unwrap_or_default();
    if !methods.contains(&"S256") {
        problems.push("`code_challenge_methods_supported` must include S256 (PKCE, RFC 7636)".to_string());
    }
    if methods.contains(&"plain") {
        warnings.push("`code_challenge_methods_supported` lists `plain`; S256 only is recommended".to_string());
    }
    if doc.get("registration_endpoint").is_some() {
        warnings
            .push("`registration_endpoint` (Dynamic Client Registration) is deprecated in MCP 2026-07-28".to_string());
    }
    if let Some(grants) = doc.get("grant_types_supported").and_then(Value::as_array)
        && grants.iter().any(|g| g == "implicit" || g == "password")
    {
        problems.push("`grant_types_supported` must not include `implicit` or `password`".to_string());
    }

    let mut out = from_problems(ID, "authorization server metadata is valid", problems);
    out.extend(warnings.into_iter().map(|w| Finding::warn(ID, w)));
    out
}

pub fn check(http: &dyn Http, expected_issuer: &str, allow_http: bool) -> Vec<Finding> {
    match fetch_json(http, ID, PATH, &["application/json"]) {
        Ok((_, doc)) => validate(&doc, expected_issuer, allow_http),
        Err(f) => f,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Status;
    use serde_json::json;

    const ISSUER: &str = "https://api.example.test";

    fn good() -> Value {
        json!({
            "issuer": ISSUER,
            "authorization_endpoint": "https://api.example.test/oauth/authorize",
            "token_endpoint": "https://api.example.test/oauth/token",
            "jwks_uri": "https://api.example.test/oauth/jwks",
            "response_types_supported": ["code"],
            "grant_types_supported": ["authorization_code", "refresh_token", "client_credentials"],
            "code_challenge_methods_supported": ["S256"]
        })
    }

    fn fails(doc: &Value) -> Vec<String> {
        validate(doc, ISSUER, false)
            .into_iter()
            .filter(|f| f.status == Status::Fail)
            .map(|f| f.detail)
            .collect()
    }

    #[test]
    fn good_document_passes() {
        let f = validate(&good(), ISSUER, false);
        assert_eq!(f.len(), 1, "{f:?}");
    }

    #[test]
    fn issuer_must_match_origin() {
        let mut d = good();
        d["issuer"] = json!("https://other.example.test");
        assert!(fails(&d).iter().any(|m| m.contains("must equal the origin")));
        d["issuer"] = json!("https://api.example.test/");
        assert!(!fails(&d).is_empty());
    }

    #[test]
    fn pkce_and_endpoints_are_required() {
        let mut d = good();
        d["code_challenge_methods_supported"] = json!(["plain"]);
        assert!(fails(&d).iter().any(|m| m.contains("S256")));
        let mut d = good();
        d.as_object_mut().expect("object").remove("token_endpoint");
        assert!(fails(&d).iter().any(|m| m.contains("token_endpoint")));
        let mut d = good();
        d["token_endpoint"] = json!("http://api.example.test/token");
        assert!(fails(&d).iter().any(|m| m.contains("https")));
        assert!(
            validate(&d, ISSUER, true)
                .iter()
                .all(|f| f.status != Status::Fail || !f.detail.contains("https"))
        );
    }

    #[test]
    fn deprecated_grants_and_dcr() {
        let mut d = good();
        d["grant_types_supported"] = json!(["implicit"]);
        assert!(fails(&d).iter().any(|m| m.contains("implicit")));
        let mut d = good();
        d["registration_endpoint"] = json!("https://api.example.test/register");
        assert!(validate(&d, ISSUER, false).iter().any(|f| f.status == Status::Warn));
    }
}
