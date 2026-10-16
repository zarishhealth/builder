//! BLUEPRINT.md 4.5: URL path segments, checked on OpenAPI documents.

use serde_json::Value;

use crate::config::{Compiled, Config};
use crate::report::Violation;

const METHODS: [&str; 8] = ["get", "put", "post", "delete", "options", "head", "patch", "trace"];

fn exempt(path: &str, cfg: &Config) -> bool {
    cfg.naming
        .url
        .exempt_prefixes
        .iter()
        .any(|p| path == p || path.starts_with(&format!("{p}/")))
}

fn words(s: &str) -> impl Iterator<Item = String> + '_ {
    s.split(['-', '_']).map(str::to_ascii_lowercase)
}

fn personal_word<'a>(text: &str, cfg: &'a Config) -> Option<&'a str> {
    let list = &cfg.naming.url.personal_data_words;
    let parts: Vec<String> = words(text).collect();
    // Single words and adjacent pairs, so `birth_date` is seen as `birthdate`.
    let pairs: Vec<String> = parts.windows(2).map(|w| format!("{}{}", w[0], w[1])).collect();
    parts
        .iter()
        .chain(pairs.iter())
        .find_map(|w| list.iter().find(|p| *p == w).map(String::as_str))
}

/// Check one path template such as `/api/v1/sites/{siteId}/devices`.
pub fn check_path(path: &str, label: &str, cfg: &Config, c: &Compiled) -> Vec<Violation> {
    let at = format!("{label}: {path}");
    let mut out = Vec::new();
    if !path.starts_with('/') {
        out.push(Violation::error("NL-URL-001", &at, "path must start with `/`"));
        return out;
    }
    if exempt(path, cfg) {
        return out;
    }
    if path.len() > 1 && path.ends_with('/') {
        out.push(Violation::error("NL-URL-002", &at, "API paths have no trailing slash"));
    }
    let segments: Vec<&str> = path.split('/').skip(1).filter(|s| !s.is_empty()).collect();
    let url = &cfg.naming.url;
    let mut literal: Vec<&str> = Vec::new();
    for seg in &segments {
        if let Some(inner) = seg.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            if !c.url_path_param.is_match(inner) {
                out.push(
                    Violation::error("NL-URL-001", &at, format!("path parameter `{inner}` must be camelCase"))
                        .with_hint("example: {siteId}"),
                );
            }
            if let Some(w) = personal_word(inner, cfg) {
                out.push(Violation::error(
                    "NL-URL-007",
                    &at,
                    format!("path parameter `{inner}` suggests personal data (`{w}`)"),
                ));
            }
            continue;
        }
        literal.push(seg);
        if seg.contains('.') {
            out.push(Violation::error(
                "NL-URL-003",
                &at,
                format!("segment `{seg}` has a file extension; use content negotiation"),
            ));
        } else if !c.url_segment.is_match(seg) {
            out.push(
                Violation::error(
                    "NL-URL-001",
                    &at,
                    format!("segment `{seg}` must be lowercase kebab-case"),
                )
                .with_hint("example: sync-sessions"),
            );
        }
        if let Some(first) = seg.split('-').next()
            && url.verb_words.iter().any(|v| v == first)
        {
            out.push(
                Violation::warning(
                    "NL-URL-004",
                    &at,
                    format!("segment `{seg}` starts with the verb `{first}`; model actions as resources"),
                )
                .with_hint("POST /sync-sessions/{id}/completion, not /complete-sync"),
            );
        }
        if let Some(w) = personal_word(seg, cfg) {
            out.push(Violation::error(
                "NL-URL-007",
                &at,
                format!("segment `{seg}` suggests personal data (`{w}`)"),
            ));
        }
    }
    // Containment depth after the `api/vN` prefix.
    let mut depth_segments = literal.as_slice();
    if depth_segments.len() >= 2
        && depth_segments[0] == url.version_prefix_root
        && c.url_version.is_match(depth_segments[1])
    {
        depth_segments = &depth_segments[2..];
    }
    if depth_segments.len() > url.max_depth {
        out.push(Violation::warning(
            "NL-URL-006",
            &at,
            format!(
                "{} levels of containment; the limit is {}",
                depth_segments.len(),
                url.max_depth
            ),
        ));
    }
    out
}

/// Check a query parameter name used on `path`.
pub fn check_query_param(name: &str, path: &str, label: &str, cfg: &Config, c: &Compiled) -> Vec<Violation> {
    if exempt(path, cfg) {
        return Vec::new();
    }
    let at = format!("{label}: {path} ?{name}");
    let mut out = Vec::new();
    if !c.url_query_param.is_match(name) {
        out.push(
            Violation::error(
                "NL-URL-005",
                &at,
                format!("query parameter `{name}` must be snake_case"),
            )
            .with_hint("example: page_size"),
        );
    }
    if let Some(w) = personal_word(name, cfg) {
        out.push(
            Violation::error(
                "NL-URL-007",
                &at,
                format!("query parameter `{name}` suggests personal data (`{w}`)"),
            )
            .with_hint("search by identifier with POST and a body"),
        );
    }
    out
}

fn resolve<'a>(doc: &'a Value, param: &'a Value) -> Option<&'a Value> {
    match param.get("$ref").and_then(Value::as_str) {
        Some(r) => doc.pointer(r.strip_prefix('#')?),
        None => Some(param),
    }
}

/// Check every path and query parameter of an OpenAPI document.
pub fn check_openapi(doc: &Value, label: &str, cfg: &Config, c: &Compiled) -> Vec<Violation> {
    let mut out = Vec::new();
    let Some(paths) = doc.get("paths").and_then(Value::as_object) else {
        return out;
    };
    for (path, item) in paths {
        out.extend(check_path(path, label, cfg, c));
        let Some(item) = item.as_object() else { continue };
        let mut param_lists: Vec<&Value> = Vec::new();
        if let Some(p) = item.get("parameters") {
            param_lists.push(p);
        }
        for m in METHODS {
            if let Some(p) = item.get(m).and_then(|op| op.get("parameters")) {
                param_lists.push(p);
            }
        }
        for list in param_lists {
            for p in list.as_array().into_iter().flatten() {
                let Some(p) = resolve(doc, p) else { continue };
                if p.get("in").and_then(Value::as_str) == Some("query")
                    && let Some(name) = p.get("name").and_then(Value::as_str)
                {
                    out.extend(check_query_param(name, path, label, cfg, c));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn setup() -> (Config, Compiled) {
        let cfg = Config::builtin().expect("cfg");
        let c = Compiled::new(&cfg).expect("compiled");
        (cfg, c)
    }

    fn rules(path: &str) -> Vec<String> {
        let (cfg, c) = setup();
        check_path(path, "t", &cfg, &c).into_iter().map(|v| v.rule).collect()
    }

    #[test]
    fn blueprint_catalog_paths_pass() {
        for p in [
            "/api/v1/sites",
            "/api/v1/sites/{siteId}",
            "/api/v1/sites/{siteId}/devices",
            "/api/v1/devices/{deviceId}",
            "/api/v1/sync-sessions",
            "/api/v1/sync-sessions/{syncSessionId}/changes",
            "/api/v1/sync-sessions/{syncSessionId}/completion",
            "/api/v1/sync-conflicts/{conflictId}",
            "/api/v1/audit-events",
            "/api/v1/report-runs/{runId}",
            "/api/v1/configuration",
            "/api/v1/openapi.json",
        ] {
            let r = rules(p);
            // openapi.json is the one documented extension in the catalogue.
            if p.ends_with("openapi.json") {
                assert_eq!(r, ["NL-URL-003"], "{p}");
            } else {
                assert!(r.is_empty(), "{p}: {r:?}");
            }
        }
    }

    #[test]
    fn exempt_paths_are_not_checked() {
        for p in [
            "/fhir/Patient/{id}",
            "/.well-known/security.txt",
            "/livez",
            "/readyz",
            "/metrics",
        ] {
            assert!(rules(p).is_empty(), "{p}");
        }
    }

    #[test]
    fn violations() {
        assert_eq!(rules("/api/v1/SyncSessions"), ["NL-URL-001"]);
        assert_eq!(rules("/api/v1/sync_sessions"), ["NL-URL-001"]);
        assert_eq!(rules("/api/v1/sites/"), ["NL-URL-002"]);
        assert_eq!(rules("/api/v1/sites/{site_id}"), ["NL-URL-001"]);
        assert_eq!(rules("/api/v1/get-sites"), ["NL-URL-004"]);
        assert_eq!(rules("/api/v1/patients/{dob}"), ["NL-URL-007"]);
        assert_eq!(rules("/api/v1/sites/{siteId}/devices/{deviceId}/keys"), ["NL-URL-006"]);
        assert_eq!(rules("sites"), ["NL-URL-001"]);
    }

    #[test]
    fn query_params() {
        let (cfg, c) = setup();
        let r = |n: &str, p: &str| -> Vec<String> {
            check_query_param(n, p, "t", &cfg, &c)
                .into_iter()
                .map(|v| v.rule)
                .collect()
        };
        assert!(r("page_size", "/api/v1/sites").is_empty());
        assert!(r("updated_since", "/api/v1/sites").is_empty());
        assert_eq!(r("pageSize", "/api/v1/sites"), ["NL-URL-005"]);
        assert_eq!(r("birth_date", "/api/v1/sites"), ["NL-URL-007"]);
        assert_eq!(r("national_id", "/api/v1/sites"), ["NL-URL-007"]);
        assert_eq!(r("dob", "/api/v1/sites"), ["NL-URL-007"]);
        assert!(r("_count", "/fhir/Observation").is_empty());
    }

    #[test]
    fn whole_document_including_refs() {
        let (cfg, c) = setup();
        let doc = json!({
            "openapi": "3.1.0",
            "paths": {
                "/api/v1/sites": {
                    "get": { "parameters": [
                        { "$ref": "#/components/parameters/PageSize" },
                        { "name": "pageToken", "in": "query" },
                        { "name": "siteId", "in": "path" }
                    ]}
                },
                "/api/v1/Bad": { "get": {} }
            },
            "components": { "parameters": { "PageSize": { "name": "pageSize", "in": "query" } } }
        });
        let v: Vec<String> = check_openapi(&doc, "t", &cfg, &c).into_iter().map(|v| v.rule).collect();
        assert_eq!(v, ["NL-URL-001", "NL-URL-005", "NL-URL-005"]);
    }
}
