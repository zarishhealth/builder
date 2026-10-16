//! OpenAPI document checks: version baseline and URL naming (reuses `zarish-naming-lint`).

use serde_json::Value;
use zarish_naming_lint::{Linter, Severity};

use crate::finding::{Finding, Status};

const ID: &str = "OPENAPI";

/// Check an OpenAPI 3.1 document: version, presence of `info.version`, and every path and query
/// parameter against the blueprint's URL rules.
pub fn check_document(doc: &Value, label: &str, linter: &Linter) -> Vec<Finding> {
    let mut out = Vec::new();
    match doc.get("openapi").and_then(Value::as_str) {
        Some(v) if v.starts_with("3.1.") => out.push(Finding::pass(ID, format!("{label}: OpenAPI {v}"))),
        Some(v) => out.push(Finding::fail(
            ID,
            format!("{label}: baseline is OpenAPI 3.1.x, got {v}"),
        )),
        None => out.push(Finding::fail(ID, format!("{label}: `openapi` field is missing"))),
    }
    if doc.pointer("/info/version").and_then(Value::as_str).is_none() {
        out.push(Finding::fail(ID, format!("{label}: `info.version` is missing")));
    }
    for v in linter.lint_openapi_document(doc, label) {
        let status = match v.severity {
            Severity::Error => Status::Fail,
            Severity::Warning => Status::Warn,
        };
        out.push(Finding::new(
            "OPENAPI-URL",
            status,
            format!("{} [{}] {}", v.path, v.rule, v.message),
        ));
    }
    out
}

/// Every operation in the document must have a path that the live server also serves.
/// `served` is the list of paths the server reported (for example from a route dump).
pub fn missing_routes(doc: &Value, served: &[String]) -> Vec<String> {
    doc.get("paths")
        .and_then(Value::as_object)
        .map(|paths| {
            paths
                .keys()
                .filter(|p| !served.iter().any(|s| s == *p))
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use zarish_naming_lint::Config;

    fn linter() -> Linter {
        Linter::new(Config::builtin().expect("builtin config")).expect("linter")
    }

    #[test]
    fn good_document_passes() {
        let doc = json!({
            "openapi": "3.1.0",
            "info": {"title": "x", "version": "1.0.0"},
            "paths": {"/api/v1/sites/{siteId}/devices": {"get": {"parameters": [
                {"name": "page_size", "in": "query"}]}}}
        });
        let f = check_document(&doc, "api", &linter());
        assert!(f.iter().all(|f| f.status == Status::Pass), "{f:?}");
    }

    #[test]
    fn bad_document_fails() {
        let doc = json!({
            "openapi": "3.0.3",
            "info": {"title": "x"},
            "paths": {"/api/v1/Sites": {}}
        });
        let f = check_document(&doc, "api", &linter());
        assert!(f.iter().filter(|f| f.status == Status::Fail).count() >= 3, "{f:?}");
    }

    #[test]
    fn missing_routes_are_listed() {
        let doc = json!({"paths": {"/api/v1/sites": {}, "/api/v1/devices": {}}});
        assert_eq!(
            missing_routes(&doc, &["/api/v1/sites".to_string()]),
            vec!["/api/v1/devices"]
        );
    }
}
