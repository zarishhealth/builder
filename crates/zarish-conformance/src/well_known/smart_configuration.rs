//! SMART App Launch: `<fhir-base>/.well-known/smart-configuration`.

use serde_json::Value;

use super::{check_endpoint, fetch_json};
use crate::finding::{Finding, from_problems};
use crate::http::Http;

const ID: &str = "WK-SMART";

fn strings<'a>(doc: &'a Value, key: &str) -> Vec<&'a str> {
    doc.get(key)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

pub fn validate(doc: &Value, allow_http: bool) -> Vec<Finding> {
    let mut problems = Vec::new();
    let mut warnings = Vec::new();

    let grants = strings(doc, "grant_types_supported");
    if grants.is_empty() {
        problems.push("`grant_types_supported` is required".to_string());
    }
    match doc.get("token_endpoint") {
        Some(v) => check_endpoint("token_endpoint", v, allow_http, &mut problems),
        None => problems.push("`token_endpoint` is required".to_string()),
    }
    if grants.contains(&"authorization_code") {
        match doc.get("authorization_endpoint") {
            Some(v) => check_endpoint("authorization_endpoint", v, allow_http, &mut problems),
            None => {
                problems.push("`authorization_endpoint` is required when authorization_code is supported".to_string())
            }
        }
    }
    let capabilities = strings(doc, "capabilities");
    if capabilities.is_empty() {
        problems.push("`capabilities` is required".to_string());
    }
    let methods = strings(doc, "code_challenge_methods_supported");
    if !methods.contains(&"S256") {
        problems.push("`code_challenge_methods_supported` must include S256".to_string());
    }
    if methods.contains(&"plain") {
        problems.push("`code_challenge_methods_supported` must not include `plain` (SMART App Launch)".to_string());
    }
    if capabilities.contains(&"sso-openid-connect") {
        for field in ["issuer", "jwks_uri"] {
            match doc.get(field) {
                Some(v) => check_endpoint(field, v, allow_http, &mut problems),
                None => problems.push(format!("`{field}` is required with the sso-openid-connect capability")),
            }
        }
    }
    if !capabilities.iter().any(|c| c.starts_with("permission-")) {
        warnings.push("no permission-* capability is advertised (SMART v2 scopes are expected)".to_string());
    }

    let mut out = from_problems(ID, "SMART configuration is valid", problems);
    out.extend(warnings.into_iter().map(|w| Finding::warn(ID, w)));
    out
}

/// `fhir_base` is the FHIR base path, e.g. `/fhir`.
pub fn check(http: &dyn Http, fhir_base: &str, allow_http: bool) -> Vec<Finding> {
    let path = format!("{}/.well-known/smart-configuration", fhir_base.trim_end_matches('/'));
    match fetch_json(http, ID, &path, &["application/json"]) {
        Ok((_, doc)) => validate(&doc, allow_http),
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
            "issuer": "https://api.example.test",
            "jwks_uri": "https://api.example.test/oauth/jwks",
            "authorization_endpoint": "https://api.example.test/oauth/authorize",
            "token_endpoint": "https://api.example.test/oauth/token",
            "grant_types_supported": ["authorization_code", "client_credentials"],
            "capabilities": ["launch-standalone", "client-public", "permission-v2", "sso-openid-connect"],
            "code_challenge_methods_supported": ["S256"]
        })
    }

    fn fails(d: &Value) -> Vec<String> {
        validate(d, false)
            .into_iter()
            .filter(|f| f.status == Status::Fail)
            .map(|f| f.detail)
            .collect()
    }

    #[test]
    fn good_document_passes() {
        let f = validate(&good(), false);
        assert_eq!(f.len(), 1, "{f:?}");
    }

    #[test]
    fn required_members() {
        for key in [
            "token_endpoint",
            "grant_types_supported",
            "capabilities",
            "authorization_endpoint",
            "issuer",
            "jwks_uri",
        ] {
            let mut d = good();
            d.as_object_mut().expect("object").remove(key);
            assert!(fails(&d).iter().any(|m| m.contains(key)), "{key}");
        }
    }

    #[test]
    fn pkce_rules() {
        let mut d = good();
        d["code_challenge_methods_supported"] = json!(["S256", "plain"]);
        assert!(fails(&d).iter().any(|m| m.contains("plain")));
        d["code_challenge_methods_supported"] = json!([]);
        assert!(fails(&d).iter().any(|m| m.contains("S256")));
    }

    #[test]
    fn missing_permission_capability_warns() {
        let mut d = good();
        d["capabilities"] = json!(["launch-standalone"]);
        assert!(validate(&d, false).iter().any(|f| f.status == Status::Warn));
    }
}
