//! A sync session: open, upload a batch, download changes, close (BLUEPRINT 8.3 and 13).

use serde_json::Value;
use zarish_conformance::identifiers::is_uuid_v7;
use zarish_conformance::{Finding, Request};

const PROTOBUF: &str = "application/x-protobuf";

/// Open a session and return its id, or the finding that explains why not.
pub(crate) fn open_session(ctx: &crate::Context, key: &str) -> Result<String, Finding> {
    let resp = ctx
        .send(
            Request::new("POST", "/api/v1/sync-sessions")
                .header("Idempotency-Key", key)
                .json(&serde_json::json!({})),
        )
        .map_err(|e| Finding::fail("E2E-SYNC-OPEN", format!("POST /api/v1/sync-sessions: {e}")))?;
    if resp.status == 401 || resp.status == 403 {
        return Err(Finding::skip("E2E-SYNC-OPEN", "no credentials with sync.write"));
    }
    if resp.status != 201 {
        return Err(Finding::fail(
            "E2E-SYNC-OPEN",
            format!("expected 201, got {}", resp.status),
        ));
    }
    let body: Value = resp
        .json()
        .map_err(|e| Finding::fail("E2E-SYNC-OPEN", format!("body is not JSON: {e}")))?;
    match body.get("syncSessionId").and_then(Value::as_str) {
        Some(id) if is_uuid_v7(id) => Ok(id.to_string()),
        other => Err(Finding::fail(
            "E2E-SYNC-OPEN",
            format!("`syncSessionId` must be a UUIDv7, got {other:?}"),
        )),
    }
}

pub fn run(ctx: &crate::Context) -> Vec<Finding> {
    let mut out = Vec::new();
    let id = match open_session(ctx, "e2e-lan-sync-open-001") {
        Ok(id) => {
            out.push(Finding::pass("E2E-SYNC-OPEN", "session opened with a UUIDv7 id"));
            id
        }
        Err(f) => return vec![f],
    };

    let changes = format!("/api/v1/sync-sessions/{id}/changes");
    let upload = Request::new("POST", &changes)
        .header("Idempotency-Key", "e2e-lan-sync-batch-001")
        .header("Content-Type", PROTOBUF);
    match ctx.send(upload) {
        Ok(r) if (200..300).contains(&r.status) => {
            out.push(Finding::pass("E2E-SYNC-UPLOAD", "empty change batch accepted"))
        }
        Ok(r) => out.push(Finding::fail(
            "E2E-SYNC-UPLOAD",
            format!("expected 2xx, got {}", r.status),
        )),
        Err(e) => out.push(Finding::fail("E2E-SYNC-UPLOAD", format!("POST {changes}: {e}"))),
    }

    match ctx.send(Request::get(&format!("{changes}?page_size=10"))) {
        Ok(r) if r.status == 200 => out.push(Finding::pass("E2E-SYNC-DOWNLOAD", "changes download answered 200")),
        Ok(r) => out.push(Finding::fail(
            "E2E-SYNC-DOWNLOAD",
            format!("expected 200, got {}", r.status),
        )),
        Err(e) => out.push(Finding::fail("E2E-SYNC-DOWNLOAD", format!("GET {changes}: {e}"))),
    }

    let completion = format!("/api/v1/sync-sessions/{id}/completion");
    match ctx.send(
        Request::new("POST", &completion)
            .header("Idempotency-Key", "e2e-lan-sync-close-001")
            .json(&serde_json::json!({})),
    ) {
        Ok(r) if (200..300).contains(&r.status) => out.push(Finding::pass("E2E-SYNC-CLOSE", "session closed")),
        Ok(r) => out.push(Finding::fail(
            "E2E-SYNC-CLOSE",
            format!("expected 2xx, got {}", r.status),
        )),
        Err(e) => out.push(Finding::fail("E2E-SYNC-CLOSE", format!("POST {completion}: {e}"))),
    }
    out
}
