//! Authentication: unauthenticated and invalid tokens are rejected the standard way, a valid token works.

use zarish_conformance::{Finding, Request, problem_details};

const PREFIX: &str = "https://zarishhealth.github.io/docs/problems/";
const PROTECTED: &str = "/api/v1/sites";

pub fn run(ctx: &crate::Context) -> Vec<Finding> {
    let mut out = Vec::new();

    match ctx.send_anonymous(Request::get(PROTECTED)) {
        Err(e) => out.push(Finding::fail("E2E-AUTH-NO-TOKEN", format!("GET {PROTECTED}: {e}"))),
        Ok(resp) => {
            out.extend(problem_details::validate("no token", &resp, 401, PREFIX));
            match resp.header("www-authenticate") {
                Some(v) if v.to_ascii_lowercase().starts_with("bearer") && v.contains("resource_metadata=") => {
                    out.push(Finding::pass(
                        "E2E-AUTH-CHALLENGE",
                        "401 carries a Bearer challenge with resource_metadata (RFC 9728)",
                    ));
                }
                other => out.push(Finding::fail(
                    "E2E-AUTH-CHALLENGE",
                    format!("401 must carry WWW-Authenticate: Bearer … resource_metadata=…, got {other:?}"),
                )),
            }
        }
    }

    match ctx.send_anonymous(Request::get(PROTECTED).bearer(Some("not-a-valid-token"))) {
        Err(e) => out.push(Finding::fail("E2E-AUTH-BAD-TOKEN", format!("GET {PROTECTED}: {e}"))),
        Ok(resp) if resp.status == 401 => out.push(Finding::pass(
            "E2E-AUTH-BAD-TOKEN",
            "invalid token is rejected with 401",
        )),
        Ok(resp) => out.push(Finding::fail(
            "E2E-AUTH-BAD-TOKEN",
            format!("invalid token: expected 401, got {}", resp.status),
        )),
    }

    match ctx.send(Request::get(PROTECTED)) {
        Err(e) => out.push(Finding::fail("E2E-AUTH-VALID-TOKEN", format!("GET {PROTECTED}: {e}"))),
        Ok(resp) if resp.status == 200 => {
            out.push(Finding::pass("E2E-AUTH-VALID-TOKEN", "configured token is accepted"))
        }
        Ok(resp) if resp.status == 401 => out.push(Finding::skip(
            "E2E-AUTH-VALID-TOKEN",
            "no valid token configured (set ZARISH_E2E_TOKEN)",
        )),
        Ok(resp) => out.push(Finding::fail(
            "E2E-AUTH-VALID-TOKEN",
            format!("expected 200, got {}", resp.status),
        )),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use zarish_conformance::testing::MockHttp;
    use zarish_conformance::{Response, Status};

    fn problem() -> Response {
        Response::new(401)
            .with_json(
                "application/problem+json",
                &json!({"type": format!("{PREFIX}unauthenticated"), "title": "Unauthenticated", "status": 401}),
            )
            .with_header(
                "www-authenticate",
                "Bearer resource_metadata=\"/.well-known/oauth-protected-resource/api/v1\"",
            )
    }

    #[test]
    fn rejected_without_token() {
        let http = MockHttp::new().with_route("GET", PROTECTED, problem());
        let ctx = crate::Context::new(Box::new(http), None);
        let f = run(&ctx);
        assert!(!f.iter().any(|f| f.status == Status::Fail), "{f:?}");
        assert!(
            f.iter()
                .any(|f| f.id == "E2E-AUTH-VALID-TOKEN" && f.status == Status::Skip)
        );
    }

    #[test]
    fn missing_challenge_fails() {
        let bare = Response::new(401).with_json(
            "application/problem+json",
            &json!({"type": format!("{PREFIX}unauthenticated"), "title": "x", "status": 401}),
        );
        let ctx = crate::Context::new(Box::new(MockHttp::new().with_route("GET", PROTECTED, bare)), None);
        assert!(
            run(&ctx)
                .iter()
                .any(|f| f.id == "E2E-AUTH-CHALLENGE" && f.status == Status::Fail)
        );
    }
}
