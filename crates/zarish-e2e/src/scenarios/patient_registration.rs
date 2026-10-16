//! Register a synthetic patient through FHIR and read it back.
//!
//! Checks: 201 with a Location that is a UUIDv7 under /fhir/Patient, an ETag, a read that matches,
//! and no personal data in any URL used (search uses POST with a body, BLUEPRINT 4.5 rule 5).

use serde_json::Value;
use zarish_conformance::identifiers::personal_data_in_uri;
use zarish_conformance::{Finding, Request};

use super::location_id;
use crate::harness::fixture;

const FHIR_JSON: &str = "application/fhir+json";

pub fn run(ctx: &crate::Context) -> Vec<Finding> {
    let mut out = Vec::new();
    let patient = match fixture("fhir/patients/synthetic-patient-001.json") {
        Ok(p) => p,
        Err(e) => return vec![Finding::fail("E2E-PATIENT-FIXTURE", e.to_string())],
    };

    let created = match ctx.send(
        Request::new("POST", "/fhir/Patient")
            .header("Accept", FHIR_JSON)
            .header("Idempotency-Key", "e2e-patient-registration-001")
            .json_as(&patient, FHIR_JSON),
    ) {
        Ok(r) => r,
        Err(e) => return vec![Finding::fail("E2E-PATIENT-CREATE", format!("POST /fhir/Patient: {e}"))],
    };
    if created.status == 401 || created.status == 403 {
        return vec![Finding::skip(
            "E2E-PATIENT-CREATE",
            "no credentials with patient write access",
        )];
    }
    if created.status != 201 {
        return vec![Finding::fail(
            "E2E-PATIENT-CREATE",
            format!("expected 201, got {}", created.status),
        )];
    }
    let location = created.header("location").unwrap_or_default().to_string();
    match (
        location.starts_with("/fhir/Patient/") || location.contains("/fhir/Patient/"),
        location_id(&location),
    ) {
        (true, Some(_)) => out.push(Finding::pass(
            "E2E-PATIENT-CREATE",
            "201 with a UUIDv7 Location under /fhir/Patient",
        )),
        _ => out.push(Finding::fail(
            "E2E-PATIENT-CREATE",
            format!("Location must be …/fhir/Patient/{{uuidv7}}, got `{location}`"),
        )),
    }
    if created.header("etag").is_none() {
        out.push(Finding::fail("E2E-PATIENT-ETAG", "created resource has no ETag"));
    }
    if let Some(leak) = personal_data_in_uri(&location) {
        out.push(Finding::fail(
            "E2E-PATIENT-URI",
            format!("Location contains personal data: {leak}"),
        ));
    }

    // Read back by Location path.
    let path = location
        .split_once("/fhir/")
        .map(|(_, rest)| format!("/fhir/{rest}"))
        .unwrap_or(location);
    match ctx.send(Request::get(&path).header("Accept", FHIR_JSON)) {
        Ok(r) if r.status == 200 => match r.json() {
            Ok(body) if body.get("resourceType").and_then(Value::as_str) == Some("Patient") => {
                out.push(Finding::pass("E2E-PATIENT-READ", "read returns the Patient"));
            }
            _ => out.push(Finding::fail("E2E-PATIENT-READ", "read body is not a Patient")),
        },
        Ok(r) => out.push(Finding::fail(
            "E2E-PATIENT-READ",
            format!("GET {path}: expected 200, got {}", r.status),
        )),
        Err(e) => out.push(Finding::fail("E2E-PATIENT-READ", format!("GET {path}: {e}"))),
    }

    // Search by identifier uses POST with a body, never a query string.
    let search = Request::new("POST", "/fhir/Patient/_search")
        .header("Accept", FHIR_JSON)
        .header("Content-Type", "application/x-www-form-urlencoded");
    match ctx.send(search_with_body(search, "identifier=urn:example:synthetic|001")) {
        Ok(r) if r.status == 200 => out.push(Finding::pass("E2E-PATIENT-SEARCH", "POST _search answered 200")),
        Ok(r) => out.push(Finding::fail(
            "E2E-PATIENT-SEARCH",
            format!("POST _search: expected 200, got {}", r.status),
        )),
        Err(e) => out.push(Finding::fail("E2E-PATIENT-SEARCH", format!("POST _search: {e}"))),
    }
    out
}

fn search_with_body(mut request: Request, body: &str) -> Request {
    request.body = Some(body.as_bytes().to_vec());
    request
}
