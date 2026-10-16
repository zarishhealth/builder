//! MCP 2026-07-28 behaviour that BLUEPRINT.md 10 requires of the Streamable HTTP endpoint.
//!
//! The checks stay on rules the blueprint states: stateless operation, the `Mcp-Method` header,
//! `server/discover`, tool-name charset and cache hints on list results.

use serde_json::{Value, json};

use crate::finding::{Finding, Status};
use crate::http::{Http, Request};

pub fn is_valid_tool_name(name: &str) -> bool {
    (1..=128).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

fn rpc(method: &str, id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {}})
}

fn call(http: &dyn Http, path: &str, method: &str, with_header: bool) -> Result<crate::http::Response, String> {
    let mut req = Request::new("POST", path)
        .header("Accept", "application/json, text/event-stream")
        .json(&rpc(method, 1));
    if with_header {
        req = req.header("Mcp-Method", method);
    }
    http.send(&req).map_err(|e| e.to_string())
}

/// Run the protocol checks against the MCP endpoint at `path` (for example `/mcp`).
pub fn check(http: &dyn Http, path: &str) -> Vec<Finding> {
    let mut out = Vec::new();

    // server/discover is mandatory and must work without any handshake.
    match call(http, path, "server/discover", true) {
        Err(e) => return vec![Finding::fail("MCP-DISCOVER", format!("POST {path}: {e}"))],
        Ok(resp) => {
            if resp.status != 200 {
                out.push(Finding::fail(
                    "MCP-DISCOVER",
                    format!("server/discover: expected 200, got {}", resp.status),
                ));
            } else {
                match resp.json() {
                    Ok(doc)
                        if doc.get("jsonrpc").and_then(Value::as_str) == Some("2.0") && doc.get("result").is_some() =>
                    {
                        out.push(Finding::pass(
                            "MCP-DISCOVER",
                            "server/discover answered with a JSON-RPC result",
                        ));
                    }
                    Ok(_) => out.push(Finding::fail(
                        "MCP-DISCOVER",
                        "server/discover reply is not a JSON-RPC 2.0 result",
                    )),
                    Err(e) => out.push(Finding::fail(
                        "MCP-DISCOVER",
                        format!("server/discover body is not JSON: {e}"),
                    )),
                }
            }
            if resp.header("mcp-session-id").is_some() {
                out.push(Finding::fail(
                    "MCP-STATELESS",
                    "response carries Mcp-Session-Id; the server must be stateless",
                ));
            } else {
                out.push(Finding::pass("MCP-STATELESS", "no Mcp-Session-Id header"));
            }
        }
    }

    // A request without the Mcp-Method header must be rejected with 400.
    match call(http, path, "tools/list", false) {
        Ok(resp) if resp.status == 400 => out.push(Finding::pass(
            "MCP-HEADERS",
            "request without Mcp-Method is rejected with 400",
        )),
        Ok(resp) => out.push(Finding::fail(
            "MCP-HEADERS",
            format!("request without Mcp-Method: expected 400, got {}", resp.status),
        )),
        Err(e) => out.push(Finding::fail("MCP-HEADERS", e)),
    }

    // tools/list: name charset and cache hints.
    match call(http, path, "tools/list", true) {
        Ok(resp) if resp.status == 200 => match resp.json() {
            Ok(doc) => out.extend(check_tools_list(&doc)),
            Err(e) => out.push(Finding::fail("MCP-TOOLS", format!("tools/list body is not JSON: {e}"))),
        },
        Ok(resp) => out.push(Finding::fail(
            "MCP-TOOLS",
            format!("tools/list: expected 200, got {}", resp.status),
        )),
        Err(e) => out.push(Finding::fail("MCP-TOOLS", e)),
    }
    out
}

/// Validate a decoded `tools/list` reply.
pub fn check_tools_list(doc: &Value) -> Vec<Finding> {
    let mut out = Vec::new();
    let Some(result) = doc.get("result") else {
        return vec![Finding::fail("MCP-TOOLS", "tools/list reply has no `result`")];
    };
    let tools = result.get("tools").and_then(Value::as_array);
    match tools {
        None => out.push(Finding::fail("MCP-TOOLS", "`result.tools` is missing")),
        Some(tools) => {
            let bad: Vec<&str> = tools
                .iter()
                .filter_map(|t| t.get("name").and_then(Value::as_str))
                .filter(|n| !is_valid_tool_name(n))
                .collect();
            if bad.is_empty() {
                out.push(Finding::pass(
                    "MCP-TOOLS",
                    format!("{} tool name(s) valid", tools.len()),
                ));
            } else {
                for n in bad {
                    out.push(Finding::fail(
                        "MCP-TOOLS",
                        format!("tool name `{n}` breaks [A-Za-z0-9_.-]{{1,128}}"),
                    ));
                }
            }
        }
    }
    let has_ttl = result.get("ttlMs").is_some();
    let has_scope = result.get("cacheScope").is_some();
    if has_ttl && has_scope {
        out.push(Finding::pass("MCP-CACHE", "list result carries ttlMs and cacheScope"));
    } else {
        out.push(Finding::new(
            "MCP-CACHE",
            Status::Warn,
            "list result should carry ttlMs and cacheScope",
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::Response;

    #[test]
    fn tool_names() {
        assert!(is_valid_tool_name("fhir.search-patients_v1"));
        assert!(!is_valid_tool_name("search patients"));
        assert!(!is_valid_tool_name(""));
        assert!(!is_valid_tool_name(&"a".repeat(129)));
    }

    #[test]
    fn tools_list_rules() {
        let good = json!({"result": {"tools": [{"name": "a.b"}], "ttlMs": 1000, "cacheScope": "public"}});
        assert!(check_tools_list(&good).iter().all(|f| f.status == Status::Pass));
        let bad = json!({"result": {"tools": [{"name": "a b"}]}});
        let f = check_tools_list(&bad);
        assert!(f.iter().any(|f| f.status == Status::Fail));
        assert!(f.iter().any(|f| f.status == Status::Warn));
    }

    /// A tiny stateless server: answers by the `Mcp-Method` header and rejects a missing one.
    struct Stateless;
    impl Http for Stateless {
        fn send(&self, req: &Request) -> Result<Response, crate::http::HttpError> {
            let method = req
                .headers
                .iter()
                .find(|(k, _)| k == "Mcp-Method")
                .map(|(_, v)| v.as_str());
            Ok(match method {
                None => Response::new(400),
                Some("server/discover") => Response::new(200)
                    .with_json("application/json", &json!({"jsonrpc": "2.0", "id": 1, "result": {"serverInfo": {"name": "x"}}})),
                Some(_) => Response::new(200).with_json(
                    "application/json",
                    &json!({"jsonrpc": "2.0", "id": 1, "result": {"tools": [], "ttlMs": 60000, "cacheScope": "public"}}),
                ),
            })
        }
    }

    #[test]
    fn stateless_server_passes() {
        let f = check(&Stateless, "/mcp");
        assert!(f.iter().all(|f| f.status == Status::Pass), "{f:?}");
    }

    #[test]
    fn session_header_fails() {
        struct Stateful;
        impl Http for Stateful {
            fn send(&self, req: &Request) -> Result<Response, crate::http::HttpError> {
                Stateless.send(req).map(|r| r.with_header("Mcp-Session-Id", "abc"))
            }
        }
        assert!(
            check(&Stateful, "/mcp")
                .iter()
                .any(|f| f.id == "MCP-STATELESS" && f.status == Status::Fail)
        );
    }
}
