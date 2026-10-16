//! `.well-known` documents served by the Rust server (BLUEPRINT.md 11.1).

pub mod api_catalog;
pub mod mcp_discovery;
pub mod oauth_protected_resource;
pub mod oauth_server_metadata;
pub mod security_txt;
pub mod smart_configuration;

use serde_json::Value;
use url::Url;

use crate::finding::Finding;
use crate::http::{Http, Request, Response};

/// Fetch a JSON document. On any problem returns findings (and no document).
pub(crate) fn fetch_json(
    http: &dyn Http,
    id: &str,
    path: &str,
    allowed_media_types: &[&str],
) -> Result<(Response, Value), Vec<Finding>> {
    let resp = http
        .send(&Request::get(path).header("Accept", allowed_media_types.join(", ").as_str()))
        .map_err(|e| vec![Finding::fail(id, format!("GET {path}: {e}"))])?;
    if resp.status != 200 {
        return Err(vec![Finding::fail(
            id,
            format!("GET {path}: expected 200, got {}", resp.status),
        )]);
    }
    let media = resp.media_type().unwrap_or_default();
    if !allowed_media_types.contains(&media.as_str()) {
        return Err(vec![Finding::fail(
            id,
            format!(
                "GET {path}: Content-Type must be {}, got `{media}`",
                allowed_media_types.join(" or ")
            ),
        )]);
    }
    match resp.json() {
        Ok(doc) => Ok((resp, doc)),
        Err(e) => Err(vec![Finding::fail(id, format!("GET {path}: body is not JSON: {e}"))]),
    }
}

/// An endpoint URL in a metadata document: absolute, https (http only when allowed for local use),
/// no fragment.
pub(crate) fn check_endpoint(field: &str, value: &Value, allow_http: bool, problems: &mut Vec<String>) {
    let Some(s) = value.as_str() else {
        problems.push(format!("`{field}` must be a string"));
        return;
    };
    match Url::parse(s) {
        Ok(u) => {
            let scheme_ok = u.scheme() == "https" || (allow_http && u.scheme() == "http");
            if !scheme_ok {
                problems.push(format!("`{field}` must use https, got {s}"));
            }
            if u.fragment().is_some() {
                problems.push(format!("`{field}` must not contain a fragment"));
            }
        }
        Err(_) => problems.push(format!("`{field}` is not an absolute URL: {s}")),
    }
}
