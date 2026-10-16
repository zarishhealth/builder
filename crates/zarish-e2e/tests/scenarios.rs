//! Scenario tests.
//!
//! `scripted_*` tests prove each scenario's logic against an in-memory server.
//! `live_*` tests run every scenario against `ZARISH_API_ORIGIN` and skip when it is not set.

use serde_json::json;
use zarish_conformance::testing::MockHttp;
use zarish_conformance::{Finding, Response, Status};
use zarish_e2e::scenarios::*;
use zarish_e2e::{Context, all};

const ID: &str = "0199c0de-0000-7000-8000-00000000abcd";

fn ctx(http: MockHttp) -> Context {
    Context::new(Box::new(http), Some("test-token".into()))
}

fn assert_clean(findings: &[Finding]) {
    assert!(!findings.is_empty());
    assert!(!findings.iter().any(|f| f.status == Status::Fail), "{findings:#?}");
}

#[test]
fn scenario_names_are_unique_kebab_case() {
    let names: Vec<_> = all().iter().map(|s| s.name).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), names.len());
    assert!(
        names
            .iter()
            .all(|n| n.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
    );
}

#[test]
fn scripted_patient_registration() {
    let created = Response::new(201)
        .with_header("location", &format!("/fhir/Patient/{ID}"))
        .with_header("etag", "W/\"1\"");
    let patient = Response::new(200).with_json("application/fhir+json", &json!({"resourceType": "Patient"}));
    let bundle = Response::new(200).with_json("application/fhir+json", &json!({"resourceType": "Bundle"}));
    let http = MockHttp::new()
        .with_route("POST", "/fhir/Patient", created)
        .with_route("GET", &format!("/fhir/Patient/{ID}"), patient)
        .with_route("POST", "/fhir/Patient/_search", bundle);
    assert_clean(&patient_registration::run(&ctx(http)));
}

#[test]
fn scripted_patient_registration_rejects_non_uuid_location() {
    let created = Response::new(201).with_header("location", "/fhir/Patient/jane-doe-1990-01-01");
    let http = MockHttp::new().with_route("POST", "/fhir/Patient", created);
    let f = patient_registration::run(&ctx(http));
    assert!(
        f.iter()
            .any(|f| f.id == "E2E-PATIENT-CREATE" && f.status == Status::Fail),
        "{f:?}"
    );
}

fn sync_server() -> MockHttp {
    let changes = format!("/api/v1/sync-sessions/{ID}/changes");
    MockHttp::new()
        .with_route(
            "POST",
            "/api/v1/sync-sessions",
            Response::new(201).with_json("application/json", &json!({"syncSessionId": ID})),
        )
        .with_route("POST", &changes, Response::new(202))
        .with_route("GET", &format!("{changes}?page_size=10"), Response::new(200))
        .with_route(
            "POST",
            &format!("/api/v1/sync-sessions/{ID}/completion"),
            Response::new(200),
        )
}

#[test]
fn scripted_lan_sync() {
    assert_clean(&lan_sync::run(&ctx(sync_server())));
}

#[test]
fn scripted_offline_reconnect() {
    assert_clean(&offline_reconnect::run(&ctx(sync_server())));
}

#[test]
fn scripted_conflict_review_queue() {
    let missing = "/api/v1/sync-conflicts/00000000-0000-7000-8000-000000000000";
    let problem = Response::new(404).with_json(
        "application/problem+json",
        &json!({"type": "https://zarishhealth.github.io/docs/problems/not-found", "title": "Not found", "status": 404}),
    );
    let http = MockHttp::new()
        .with_route(
            "GET",
            "/api/v1/sync-conflicts",
            Response::new(200).with_json("application/json", &json!({"items": []})),
        )
        .with_route("PATCH", missing, problem);
    assert_clean(&conflict_review_queue::run(&ctx(http)));
}

#[test]
fn scripted_mcp_read_only_access() {
    let tools = |hint: bool| {
        Response::new(200).with_json(
            "application/json",
            &json!({"jsonrpc": "2.0", "id": 1, "result": {
                "tools": [{"name": "fhir.search-patients", "annotations": {"readOnlyHint": hint}}],
                "ttlMs": 60000, "cacheScope": "public"}}),
        )
    };
    assert_clean(&mcp_read_only_access::run(&ctx(MockHttp::new().with_route(
        "POST",
        "/mcp",
        tools(true),
    ))));
    let f = mcp_read_only_access::run(&ctx(MockHttp::new().with_route("POST", "/mcp", tools(false))));
    assert!(f.iter().any(|f| f.id == "E2E-MCP-READONLY" && f.status == Status::Fail));
}

#[test]
fn scripted_auth_token_lifecycle_needs_challenge() {
    let http = MockHttp::new().with_route("GET", "/api/v1/sites", Response::new(200));
    let f = auth_token_lifecycle::run(&ctx(http));
    assert!(
        f.iter().any(|f| f.status == Status::Fail),
        "an open endpoint must fail the auth scenario"
    );
}

#[test]
fn live_scenarios_against_configured_server() {
    let Some(ctx) = Context::from_env() else {
        eprintln!("ZARISH_API_ORIGIN not set: live scenarios skipped");
        return;
    };
    let mut failures = Vec::new();
    for scenario in all() {
        for finding in (scenario.run)(&ctx) {
            if finding.status == Status::Fail {
                failures.push(format!("{}: {} {}", scenario.name, finding.id, finding.detail));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
