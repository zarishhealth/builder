//! A device that lost the connection replays the same change batch: the server must treat the
//! replay as the same request (idempotency) and answer identically.

use zarish_conformance::{Finding, Request};

use super::lan_sync::open_session;

pub fn run(ctx: &crate::Context) -> Vec<Finding> {
    let id = match open_session(ctx, "e2e-offline-reconnect-open-001") {
        Ok(id) => id,
        Err(f) => return vec![f],
    };
    let path = format!("/api/v1/sync-sessions/{id}/changes");
    let send = || {
        ctx.send(
            Request::new("POST", &path)
                .header("Idempotency-Key", "e2e-offline-reconnect-batch-001")
                .header("Content-Type", "application/x-protobuf"),
        )
    };
    let (first, second) = match (send(), send()) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return vec![Finding::fail("E2E-RECONNECT-REPLAY", format!("POST {path}: {e}"))],
    };
    if first.status != second.status {
        return vec![Finding::fail(
            "E2E-RECONNECT-REPLAY",
            format!("replay answered {} after first answer {}", second.status, first.status),
        )];
    }
    if first.body != second.body {
        return vec![Finding::fail(
            "E2E-RECONNECT-REPLAY",
            "replay body differs from the first answer",
        )];
    }
    vec![Finding::pass(
        "E2E-RECONNECT-REPLAY",
        "replayed batch answered identically",
    )]
}
