//! MCP tools exposed by the platform are read-only unless explicitly marked otherwise
//! (BLUEPRINT 10 safety rules). Every tool must say so with the `readOnlyHint` annotation.

use serde_json::{Value, json};
use zarish_conformance::{Finding, Request, mcp_protocol};

pub fn run(ctx: &crate::Context) -> Vec<Finding> {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}});
    let request = Request::new("POST", "/mcp")
        .header("Accept", "application/json, text/event-stream")
        .header("Mcp-Method", "tools/list")
        .json(&body);
    let resp = match ctx.send(request) {
        Ok(r) => r,
        Err(e) => return vec![Finding::fail("E2E-MCP-READONLY", format!("POST /mcp: {e}"))],
    };
    if resp.status == 401 || resp.status == 403 {
        return vec![Finding::skip("E2E-MCP-READONLY", "no credentials for the MCP endpoint")];
    }
    let doc: Value = match resp.json() {
        Ok(d) => d,
        Err(e) => return vec![Finding::fail("E2E-MCP-READONLY", format!("body is not JSON: {e}"))],
    };
    let mut out = mcp_protocol::check_tools_list(&doc);
    let tools = doc
        .pointer("/result/tools")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let writers: Vec<String> = tools
        .iter()
        .filter(|t| t.pointer("/annotations/readOnlyHint").and_then(Value::as_bool) != Some(true))
        .filter_map(|t| t.get("name").and_then(Value::as_str).map(str::to_string))
        .collect();
    if writers.is_empty() {
        out.push(Finding::pass(
            "E2E-MCP-READONLY",
            format!("{} tool(s), all marked readOnlyHint", tools.len()),
        ));
    } else {
        for name in writers {
            out.push(Finding::fail(
                "E2E-MCP-READONLY",
                format!("tool `{name}` is not marked readOnlyHint=true"),
            ));
        }
    }
    out
}
