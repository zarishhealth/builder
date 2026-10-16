//! RFC 9727: `/.well-known/api-catalog` (a Linkset, RFC 9264).

use serde_json::Value;

use crate::finding::{Finding, from_problems};
use crate::http::{Http, Request};

const ID: &str = "WK-API-CATALOG";
const PATH: &str = "/.well-known/api-catalog";
const MEDIA_TYPE: &str = "application/linkset+json";
const PROFILE: &str = "https://www.rfc-editor.org/info/rfc9727";

/// Validate the JSON body: a `linkset` array whose entries have an `anchor`, with at least one
/// `service-desc` or `service-doc` link that has an `href`.
pub fn validate_body(doc: &Value) -> Vec<String> {
    let mut problems = Vec::new();
    let Some(linkset) = doc.get("linkset").and_then(Value::as_array) else {
        return vec!["`linkset` array is missing".to_string()];
    };
    if linkset.is_empty() {
        problems.push("`linkset` is empty".to_string());
    }
    let mut described = 0usize;
    for (i, entry) in linkset.iter().enumerate() {
        if entry.get("anchor").and_then(Value::as_str).is_none() {
            problems.push(format!("linkset[{i}] has no `anchor`"));
        }
        for rel in ["service-desc", "service-doc", "status"] {
            for link in entry.get(rel).and_then(Value::as_array).into_iter().flatten() {
                if link.get("href").and_then(Value::as_str).is_none() {
                    problems.push(format!("linkset[{i}] `{rel}` link has no `href`"));
                } else if rel != "status" {
                    described += 1;
                }
            }
        }
    }
    if described == 0 {
        problems.push("no `service-desc` or `service-doc` link (the catalog describes no API)".to_string());
    }
    problems
}

/// GET and HEAD the catalog.
pub fn check(http: &dyn Http) -> Vec<Finding> {
    let resp = match http.send(&Request::get(PATH).header("Accept", MEDIA_TYPE)) {
        Ok(r) => r,
        Err(e) => return vec![Finding::fail(ID, format!("GET {PATH}: {e}"))],
    };
    if resp.status != 200 {
        return vec![Finding::fail(
            ID,
            format!("GET {PATH}: expected 200, got {}", resp.status),
        )];
    }
    let mut problems = Vec::new();
    let mut warnings = Vec::new();
    if resp.media_type().as_deref() != Some(MEDIA_TYPE) {
        problems.push(format!(
            "Content-Type must be {MEDIA_TYPE}, got {:?}",
            resp.header("content-type")
        ));
    }
    match resp.content_type_param("profile") {
        Some(p) if p == PROFILE => {}
        _ => warnings.push(format!("Content-Type should carry profile=\"{PROFILE}\"")),
    }
    match resp.json() {
        Ok(doc) => problems.extend(validate_body(&doc)),
        Err(e) => problems.push(format!("body is not JSON: {e}")),
    }

    match http.send(&Request::new("HEAD", PATH)) {
        Ok(head) => {
            if head.status != 200 {
                problems.push(format!("HEAD {PATH}: expected 200, got {}", head.status));
            } else if !head.header_all("link").iter().any(|l| l.contains("api-catalog")) {
                warnings.push("HEAD response has no Link header with rel=\"api-catalog\"".to_string());
            }
        }
        Err(e) => problems.push(format!("HEAD {PATH}: {e}")),
    }

    let mut out = from_problems(ID, "API catalog is a valid linkset", problems);
    out.extend(warnings.into_iter().map(|w| Finding::warn(ID, w)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Status;
    use crate::http::Response;
    use crate::testing::MockHttp;
    use serde_json::json;

    fn catalog() -> Value {
        json!({ "linkset": [
            { "anchor": "https://api.example.test/api/v1",
              "service-desc": [{ "href": "https://api.example.test/api/v1/openapi.json", "type": "application/json" }],
              "service-doc": [{ "href": "https://zarishhealth.github.io/docs/", "type": "text/html" }] },
            { "anchor": "https://api.example.test/fhir",
              "service-desc": [{ "href": "https://api.example.test/fhir/metadata" }] }
        ]})
    }

    #[test]
    fn body_validation() {
        assert!(validate_body(&catalog()).is_empty());
        assert!(!validate_body(&json!({})).is_empty());
        assert!(!validate_body(&json!({"linkset": []})).is_empty());
        let no_anchor = json!({"linkset": [{ "service-desc": [{"href": "x"}] }]});
        assert!(validate_body(&no_anchor).iter().any(|p| p.contains("anchor")));
        let no_desc = json!({"linkset": [{ "anchor": "x" }]});
        assert!(validate_body(&no_desc).iter().any(|p| p.contains("describes no API")));
        let no_href = json!({"linkset": [{ "anchor": "x", "service-desc": [{"type": "t"}] }]});
        assert!(validate_body(&no_href).iter().any(|p| p.contains("href")));
    }

    fn served(profile: bool, head_link: bool) -> MockHttp {
        let ct = if profile {
            format!("{MEDIA_TYPE}; profile=\"{PROFILE}\"")
        } else {
            MEDIA_TYPE.to_string()
        };
        let mut http = MockHttp::new();
        http.route(
            "GET",
            PATH,
            Response::new(200)
                .with_header("content-type", &ct)
                .with_body(catalog().to_string()),
        );
        let mut head = Response::new(200);
        if head_link {
            head = head.with_header("link", "</.well-known/api-catalog>; rel=\"api-catalog\"");
        }
        http.route("HEAD", PATH, head);
        http
    }

    #[test]
    fn full_pass() {
        let f = check(&served(true, true));
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!(f[0].status, Status::Pass);
    }

    #[test]
    fn missing_profile_and_link_only_warn() {
        let f = check(&served(false, false));
        assert_eq!(f.iter().filter(|f| f.status == Status::Warn).count(), 2);
        assert!(!f.iter().any(|f| f.status == Status::Fail));
    }

    #[test]
    fn wrong_media_type_fails() {
        let mut http = MockHttp::new();
        http.route(
            "GET",
            PATH,
            Response::new(200)
                .with_header("content-type", "application/json")
                .with_body(catalog().to_string()),
        );
        http.route("HEAD", PATH, Response::new(200));
        assert!(check(&http).iter().any(|f| f.status == Status::Fail));
    }
}
