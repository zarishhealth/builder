//! Standards and protocol conformance checks against a running ZarishHealth server.
//!
//! Every check takes an [`http::Http`], so the same code runs against a live server
//! ([`http::LiveHttp`]) or an in-memory mock ([`testing::MockHttp`]).

pub mod fhir_capability;
pub mod finding;
pub mod headers;
pub mod http;
pub mod identifiers;
pub mod mcp_protocol;
pub mod openapi;
pub mod problem_details;
pub mod testing;
pub mod well_known;

use time::OffsetDateTime;

pub use finding::{ConformanceReport, Finding, Status};
pub use http::{Http, HttpError, LiveHttp, Request, Response};

/// What to check and where. Paths are relative to the server origin.
#[derive(Debug, Clone)]
pub struct Target {
    /// Origin of the server, for example `http://localhost:8080`.
    pub base_url: String,
    pub fhir_base: String,
    pub mcp_path: String,
    pub mcp_card_path: String,
    /// Path of the protected MCP resource, used to build the RFC 9728 metadata path.
    pub protected_resource_path: String,
    pub problem_type_prefix: String,
    /// Path that does not exist, to provoke a problem response.
    pub missing_path: String,
}

impl Target {
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            fhir_base: "/fhir".to_string(),
            mcp_path: "/mcp".to_string(),
            mcp_card_path: well_known::mcp_discovery::DEFAULT_PATH.to_string(),
            protected_resource_path: "/mcp".to_string(),
            problem_type_prefix: "https://zarishhealth.github.io/docs/problems/".to_string(),
            missing_path: "/api/v1/conformance-probe-does-not-exist".to_string(),
        }
    }

    /// Plain http is accepted only for local development origins.
    pub fn allow_http(&self) -> bool {
        self.base_url.starts_with("http://")
    }
}

/// Run every check group and collect the findings.
pub fn run_all(http: &dyn Http, target: &Target, now: OffsetDateTime) -> ConformanceReport {
    let allow_http = target.allow_http();
    let mut findings = Vec::new();

    findings.extend(well_known::security_txt::check(http, now));
    findings.extend(well_known::api_catalog::check(http));
    findings.extend(well_known::oauth_server_metadata::check(
        http,
        &target.base_url,
        allow_http,
    ));
    findings.extend(well_known::oauth_protected_resource::check(
        http,
        &target.base_url,
        &target.protected_resource_path,
        allow_http,
    ));
    findings.extend(well_known::smart_configuration::check(
        http,
        &target.fhir_base,
        allow_http,
    ));
    findings.extend(well_known::mcp_discovery::check(http, &target.mcp_card_path));

    findings.extend(fhir_capability::check(http, &target.fhir_base));
    findings.extend(mcp_protocol::check(http, &target.mcp_path));

    match http.send(&Request::get(&target.missing_path).header("Accept", "application/json")) {
        Ok(resp) => {
            findings.extend(problem_details::validate(
                "unknown path",
                &resp,
                404,
                &target.problem_type_prefix,
            ));
            findings.extend(headers::check_security_headers("unknown path", &resp, false));
            findings.push(headers::check_cors_not_wildcard("unknown path", &resp));
        }
        Err(e) => findings.push(Finding::fail(
            "PROBLEM-DETAILS",
            format!("GET {}: {e}", target.missing_path),
        )),
    }

    ConformanceReport {
        base_url: target.base_url.clone(),
        findings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_defaults() {
        let t = Target::new("http://localhost:8080/");
        assert_eq!(t.base_url, "http://localhost:8080");
        assert!(t.allow_http());
        assert!(!Target::new("https://api.example.test").allow_http());
    }

    #[test]
    fn unreachable_server_fails_every_group() {
        let http = testing::MockHttp::new();
        let report = run_all(&http, &Target::new("http://localhost:1"), OffsetDateTime::UNIX_EPOCH);
        assert!(report.failed());
        assert_eq!(report.count(Status::Pass), 0);
    }
}
