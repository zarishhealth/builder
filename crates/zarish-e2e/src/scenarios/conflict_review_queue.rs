//! Clinical conflicts go to the review queue (BLUEPRINT 13); resolving one needs `If-Match`.

use serde_json::Value;
use zarish_conformance::{Finding, Request, problem_details};

const PREFIX: &str = "https://zarishhealth.github.io/docs/problems/";
const QUEUE: &str = "/api/v1/sync-conflicts";

pub fn run(ctx: &crate::Context) -> Vec<Finding> {
    let mut out = Vec::new();

    match ctx.send(Request::get(QUEUE).header("Accept", "application/json")) {
        Err(e) => return vec![Finding::fail("E2E-CONFLICT-LIST", format!("GET {QUEUE}: {e}"))],
        Ok(r) if r.status == 401 || r.status == 403 => {
            return vec![Finding::skip("E2E-CONFLICT-LIST", "no credentials with sync.review")];
        }
        Ok(r) if r.status != 200 => {
            return vec![Finding::fail(
                "E2E-CONFLICT-LIST",
                format!("expected 200, got {}", r.status),
            )];
        }
        Ok(r) => match r.json() {
            Ok(body) if body.get("items").is_some_and(Value::is_array) => {
                out.push(Finding::pass(
                    "E2E-CONFLICT-LIST",
                    "review queue answers with an `items` array",
                ));
            }
            _ => out.push(Finding::fail(
                "E2E-CONFLICT-LIST",
                "body must be an object with an `items` array",
            )),
        },
    }

    // Resolving an unknown conflict is a 404 problem, not a silent success.
    let missing = format!("{QUEUE}/00000000-0000-7000-8000-000000000000");
    match ctx.send(
        Request::new("PATCH", &missing)
            .header("If-Match", "\"unknown\"")
            .json_as(&serde_json::json!({"resolution": "keep-local"}), "application/json"),
    ) {
        Ok(r) => out.extend(problem_details::validate("unknown conflict", &r, 404, PREFIX)),
        Err(e) => out.push(Finding::fail("E2E-CONFLICT-RESOLVE", format!("PATCH {missing}: {e}"))),
    }
    out
}
