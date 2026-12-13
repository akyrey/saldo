//! A Model Context Protocol (MCP) server at `POST /api/v1/mcp` (Phase 14),
//! so an AI assistant can answer questions from the household's data.
//!
//! MCP is JSON-RPC 2.0 over HTTP ("Streamable HTTP" transport). This server
//! uses the simplest form the specification allows: no sessions and no
//! server-sent events, so every request gets one JSON response. A request
//! without an `id` is a notification and gets `202 Accepted` with no body.
//!
//! The JSON is handled as `serde_json::Value`, a dynamic value: like the
//! array `json_decode($body, true)` gives in PHP, or Go's `map[string]any`.
//! We look fields up by name and `match` on the method.
//!
//! Most tools only read; [`writes`] holds the few that change categories,
//! tags and transactions. Only bearer tokens are accepted ([`BearerAuth`]):
//! personal access tokens, or OAuth tokens from a connected app ([`oauth`]).

mod calls;
mod filters;
pub mod oauth;
mod tools;
mod transactions;
mod writes;

use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use saldo_app::ctx::HouseholdCtx;
use serde_json::{Value, json};

use crate::auth::BearerAuth;
use crate::state::AppState;

/// Protocol versions this server speaks, newest first. A client asking for
/// one of them gets it; any other gets the newest.
const PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

// JSON-RPC 2.0 error codes.
const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

/// What the assistant is told when it connects.
const INSTRUCTIONS: &str = "Saldo is a personal finance ledger. Amounts are decimal \
strings in their currency, never converted between currencies. Income is deposits and \
expenses are withdrawals; transfers between own accounts are neither. Call household_info \
first to learn today's date and the primary currency, and the list_* tools to find IDs. \
Tools that change data (create_*, update_*, delete_*, merge_*) act at once and cannot be \
undone from here: confirm what will change with the owner before calling them.";

/// `POST /api/v1/mcp`: one JSON-RPC message in, one out.
pub async fn handle(
    State(state): State<AppState>,
    BearerAuth(auth): BearerAuth,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !origin_allowed(&headers, &state) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(message) = serde_json::from_slice::<Value>(&body) else {
        return error_response(Value::Null, PARSE_ERROR, "body is not JSON");
    };
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        // A client's answer to a server request: this server sends none, so
        // there is nothing to do with it.
        if message.get("result").is_some() || message.get("error").is_some() {
            return StatusCode::ACCEPTED.into_response();
        }
        return error_response(id_of(&message), INVALID_REQUEST, "not a JSON-RPC request");
    };
    // A notification (no `id`), such as `notifications/initialized`, needs
    // no answer.
    let Some(id) = message.get("id").cloned() else {
        return StatusCode::ACCEPTED.into_response();
    };
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    match dispatch(&state, &auth.ctx, method, &params).await {
        Ok(result) => Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })).into_response(),
        Err((code, text)) => error_response(id, code, &text),
    }
}

/// `GET /api/v1/mcp`: this server opens no event stream.
pub async fn no_stream() -> StatusCode {
    StatusCode::METHOD_NOT_ALLOWED
}

async fn dispatch(
    state: &AppState,
    ctx: &HouseholdCtx,
    method: &str,
    params: &Value,
) -> Result<Value, (i64, String)> {
    match method {
        "initialize" => Ok(initialize(params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools::definitions() })),
        "tools/call" => call_tool(state, ctx, params).await,
        other => Err((METHOD_NOT_FOUND, format!("unknown method {other:?}"))),
    }
}

fn initialize(params: &Value) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = PROTOCOL_VERSIONS
        .into_iter()
        .find(|v| Some(*v) == asked)
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "saldo", "version": env!("CARGO_PKG_VERSION") },
        "instructions": INSTRUCTIONS,
    })
}

/// Runs a tool. An unknown tool is a protocol error; a tool that fails
/// (bad arguments, a date out of range) answers normally with `isError`,
/// so the assistant reads the message and can try again.
async fn call_tool(
    state: &AppState,
    ctx: &HouseholdCtx,
    params: &Value,
) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or((INVALID_PARAMS, "params.name is required".to_string()))?;
    if !tools::exists(name) {
        return Err((INVALID_PARAMS, format!("unknown tool {name:?}")));
    }
    let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
    let result = match calls::run(state, ctx, name, arguments).await {
        Ok(value) => json!({
            "content": [{ "type": "text", "text": value.to_string() }],
            "structuredContent": value,
            "isError": false,
        }),
        Err(message) => json!({
            "content": [{ "type": "text", "text": message }],
            "isError": true,
        }),
    };
    Ok(result)
}

/// The specification asks servers to check `Origin` against DNS rebinding.
/// Assistants send none; a browser page may only come from Saldo itself or
/// an allowed origin (the desktop app).
fn origin_allowed(headers: &HeaderMap, state: &AppState) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    let config = &state.config;
    origin == config.public_origin.as_str()
        || config.allowed_origins.iter().any(|o| origin == o.as_str())
}

fn id_of(message: &Value) -> Value {
    message.get("id").cloned().unwrap_or(Value::Null)
}

/// JSON-RPC errors travel in a 200 response, as the transport specifies.
fn error_response(id: Value, code: i64, message: &str) -> Response {
    Json(json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    }))
    .into_response()
}
