#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

//! The MCP endpoint (Phase 14): JSON-RPC over `POST /api/v1/mcp`, bearer
//! tokens only, read-only tools answering from the household's data.

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};

const MCP: &str = "/api/v1/mcp";

/// A household with two accounts, a category and two withdrawals; returns
/// a bearer token.
async fn seeded() -> (TestServer, Auth) {
    let server = server().await;
    let cookie = Auth::Cookie(server.setup_and_login().await);
    let created = server
        .post("/api/v1/auth/tokens", json!({ "name": "claude" }), &cookie)
        .await;
    let bearer = Auth::Bearer(created.body["data"]["token"].as_str().unwrap().to_string());
    let create = |path: &'static str, body: Value| {
        let server = &server;
        let cookie = cookie.clone();
        async move {
            let response = server.post(path, body, &cookie).await;
            assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
            response.body["data"]["id"].as_str().unwrap().to_string()
        }
    };
    let checking = create(
        "/api/v1/accounts",
        json!({ "name": "Checking", "type": "asset", "iban": "IT60X0542811101000000123456" }),
    )
    .await;
    let bar = create(
        "/api/v1/accounts",
        json!({ "name": "Bar Roma", "type": "expense" }),
    )
    .await;
    let food = create("/api/v1/categories", json!({ "name": "Eating out" })).await;
    for (date, amount, category) in [
        ("2026-11-02", "4.50", Some(&food)),
        ("2026-11-09", "12", None),
    ] {
        let split = json!({ "date": date, "description": "coffee", "source_id": checking,
            "destination_id": bar, "amount": amount, "category_id": category });
        create("/api/v1/transactions", json!({ "splits": [split] })).await;
    }
    (server, bearer)
}

async fn rpc(server: &TestServer, auth: &Auth, body: Value) -> Response {
    server.post(MCP, body, auth).await
}

/// Calls a tool and returns its structured result, asserting it succeeded.
async fn tool(server: &TestServer, auth: &Auth, name: &str, arguments: Value) -> Value {
    let body = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": { "name": name, "arguments": arguments } });
    let response = rpc(server, auth, body).await;
    assert_eq!(response.status, StatusCode::OK);
    let result = &response.body["result"];
    assert_eq!(result["isError"], false, "{name}: {}", response.body);
    let text = result["content"][0]["text"].as_str().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(text).unwrap(),
        result["structuredContent"]
    );
    result["structuredContent"].clone()
}

#[tokio::test]
async fn initialize_ping_and_list_tools() {
    let (server, bearer) = seeded().await;

    let init = rpc(
        &server,
        &bearer,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2025-03-26", "capabilities": {},
                    "clientInfo": { "name": "test", "version": "1" } } }),
    )
    .await;
    assert_eq!(init.status, StatusCode::OK);
    assert_eq!(init.body["id"], 1);
    assert_eq!(init.body["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(init.body["result"]["serverInfo"]["name"], "saldo");
    assert!(init.body["result"]["capabilities"]["tools"].is_object());

    let unknown_version = rpc(
        &server,
        &bearer,
        json!({ "jsonrpc": "2.0", "id": 2,
        "method": "initialize", "params": { "protocolVersion": "1999-01-01" } }),
    )
    .await;
    assert_eq!(
        unknown_version.body["result"]["protocolVersion"],
        "2025-06-18"
    );

    let notified = rpc(
        &server,
        &bearer,
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    )
    .await;
    assert_eq!(notified.status, StatusCode::ACCEPTED);
    assert_eq!(notified.body, Value::Null);

    let ping = rpc(
        &server,
        &bearer,
        json!({ "jsonrpc": "2.0", "id": "p", "method": "ping" }),
    )
    .await;
    assert_eq!(
        ping.body,
        json!({ "jsonrpc": "2.0", "id": "p", "result": {} })
    );

    let list = rpc(
        &server,
        &bearer,
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }),
    )
    .await;
    let names: Vec<_> = list.body["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    assert!(names.contains(&"search_transactions".to_string()));
    assert_eq!(names.len(), 14);
}

#[tokio::test]
async fn answers_questions_from_the_data() {
    let (server, bearer) = seeded().await;

    let info = tool(&server, &bearer, "household_info", json!({})).await;
    assert_eq!(info["today"], "2026-11-13");
    assert_eq!(info["primary_currency"], "EUR");

    let accounts = tool(&server, &bearer, "list_accounts", json!({})).await;
    let checking = &accounts["accounts"][0];
    assert_eq!(checking["name"], "Checking");
    assert_eq!(checking["balance"], "-16.50");
    assert!(
        checking.get("iban").is_none(),
        "account numbers never leave"
    );
    let payees = tool(&server, &bearer, "list_accounts", json!({ "q": "roma" })).await;
    assert_eq!(payees["accounts"][0]["name"], "Bar Roma");

    let found = tool(
        &server,
        &bearer,
        "search_transactions",
        json!({ "from": "2026-11-01", "category_id": "none" }),
    )
    .await;
    assert_eq!(found["total"], 1);
    let split = &found["splits"][0];
    assert_eq!(split["amount"], "12.00");
    assert_eq!(split["source"]["name"], "Checking");
    assert_eq!(split["destination"]["name"], "Bar Roma");

    let categorised = tool(
        &server,
        &bearer,
        "search_transactions",
        json!({ "q": "coffee" }),
    )
    .await;
    let names: Vec<_> = categorised["splits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["category"]["name"].clone())
        .collect();
    assert_eq!(names, [Value::Null, json!("Eating out")], "newest first");

    let breakdown = tool(
        &server,
        &bearer,
        "spending_breakdown",
        json!({ "from": "2026-11-01", "to": "2026-11-30", "by": "counterparty" }),
    )
    .await;
    let item = &breakdown["currencies"][0]["items"][0];
    assert_eq!(
        (item["name"].clone(), item["expenses"].clone()),
        (json!("Bar Roma"), json!("16.50"))
    );

    let flow = tool(
        &server,
        &bearer,
        "cash_flow",
        json!({ "from": "2026-11-01", "to": "2026-11-30" }),
    )
    .await;
    assert_eq!(flow["currencies"][0]["expenses"], "16.50");

    let attention = tool(&server, &bearer, "needs_attention", json!({})).await;
    assert_eq!(attention["uncategorised"]["count"], 1);

    for (name, args) in [
        ("list_categories", json!({})),
        ("list_tags", json!({ "q": "x" })),
        ("list_budgets", json!({})),
        ("list_bills", json!({})),
        (
            "net_worth",
            json!({ "from": "2026-01-01", "to": "2026-11-30", "interval": "month" }),
        ),
        (
            "budget_vs_actual",
            json!({ "from": "2026-11-01", "to": "2026-11-30" }),
        ),
        ("year_over_year", json!({ "years": 2 })),
        ("safe_to_spend", Value::Null),
    ] {
        let result = tool(&server, &bearer, name, args).await;
        assert!(result.is_object(), "{name}");
    }
}

#[tokio::test]
async fn tool_failures_are_results_the_assistant_can_read() {
    let (server, bearer) = seeded().await;
    let call = |name: &str, arguments: Value| {
        json!({ "jsonrpc": "2.0", "id": 9, "method": "tools/call",
            "params": { "name": name, "arguments": arguments } })
    };

    let misspelt = rpc(
        &server,
        &bearer,
        call("cash_flow", json!({ "from": "2026-01-01", "too": "x" })),
    )
    .await;
    assert_eq!(misspelt.body["result"]["isError"], true);
    let backwards = rpc(
        &server,
        &bearer,
        call(
            "cash_flow",
            json!({ "from": "2026-02-01", "to": "2026-01-01" }),
        ),
    )
    .await;
    assert_eq!(backwards.body["result"]["isError"], true);
    assert!(
        backwards.body["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("to")
    );

    let unknown_tool = rpc(&server, &bearer, call("delete_everything", json!({}))).await;
    assert_eq!(unknown_tool.body["error"]["code"], -32602);
    let unknown_method = rpc(
        &server,
        &bearer,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "resources/list" }),
    )
    .await;
    assert_eq!(unknown_method.body["error"]["code"], -32601);
    let not_rpc = rpc(&server, &bearer, json!({ "hello": "world" })).await;
    assert_eq!(not_rpc.body["error"]["code"], -32600);
}

#[tokio::test]
async fn only_bearer_tokens_get_in() {
    let server = server().await;
    let cookie = Auth::Cookie(server.setup_and_login().await);
    let ping = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" });

    let with_cookie = rpc(&server, &cookie, ping.clone()).await;
    assert_eq!(with_cookie.status, StatusCode::UNAUTHORIZED);
    let anonymous = rpc(&server, &Auth::None, ping.clone()).await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    let wrong = rpc(&server, &Auth::Bearer("not-a-token".into()), ping).await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);

    let stream = server.send(Method::GET, MCP, None, &cookie).await;
    assert_eq!(stream.status, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn foreign_origins_and_client_responses() {
    let (server, bearer) = seeded().await;
    let Auth::Bearer(token) = &bearer else {
        unreachable!()
    };
    let ping = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }).to_string();
    let request = |origin: &str| {
        axum::http::Request::post(MCP)
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .header("origin", origin)
            .body(axum::body::Body::from(ping.clone()))
            .unwrap()
    };
    let foreign = status_of(&server, request("https://evil.example")).await;
    assert_eq!(foreign, StatusCode::FORBIDDEN);
    let own = status_of(&server, request(ORIGIN)).await;
    assert_eq!(own, StatusCode::OK);

    let answer = rpc(
        &server,
        &bearer,
        json!({ "jsonrpc": "2.0", "id": 5, "result": {} }),
    )
    .await;
    assert_eq!(answer.status, StatusCode::ACCEPTED);
}

async fn status_of(
    server: &TestServer,
    request: axum::http::Request<axum::body::Body>,
) -> StatusCode {
    use tower::ServiceExt;
    server
        .router
        .clone()
        .oneshot(request)
        .await
        .unwrap()
        .status()
}
