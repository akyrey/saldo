#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

//! Phase 14 over HTTP: bulk edit and "needs attention".

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

async fn create(server: &TestServer, auth: &Auth, path: &str, body: Value) -> Value {
    let response = server.post(path, body, auth).await;
    assert_eq!(
        response.status,
        StatusCode::CREATED,
        "{path}: {}",
        response.body
    );
    response.body["data"].clone()
}

fn id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_string()
}

/// Two uncategorised withdrawals; returns their group IDs and a category ID.
async fn seed(server: &TestServer, auth: &Auth) -> (Vec<String>, String) {
    let account = |name: &str, kind: &str| json!({ "name": name, "type": kind });
    let checking = id(&create(
        server,
        auth,
        "/api/v1/accounts",
        account("Checking", "asset"),
    )
    .await);
    let food = id(&create(server, auth, "/api/v1/accounts", account("Food", "expense")).await);
    let mut groups = Vec::new();
    for date in ["2026-11-10", "2026-11-11"] {
        let split = json!({ "date": date, "description": "shop", "source_id": checking,
            "destination_id": food, "amount": "9.99" });
        let body = json!({ "splits": [split] });
        groups.push(id(&create(server, auth, "/api/v1/transactions", body).await));
    }
    let category = id(&create(
        server,
        auth,
        "/api/v1/categories",
        json!({ "name": "Groceries" }),
    )
    .await);
    (groups, category)
}

#[tokio::test]
async fn bulk_update_and_delete_over_http() {
    let server = server().await;
    let auth = Auth::Cookie(server.setup_and_login().await);
    let (groups, category) = seed(&server, &auth).await;

    let updated = server
        .post(
            "/api/v1/transactions/bulk-update",
            json!({ "group_ids": groups, "category_id": category }),
            &auth,
        )
        .await;
    assert_eq!(updated.status, StatusCode::OK, "{}", updated.body);
    assert_eq!(updated.body["data"]["updated"].as_array().unwrap().len(), 2);
    assert_eq!(updated.body["data"]["unchanged"], 0);
    assert_eq!(
        updated.body["data"]["updated"][0]["splits"][0]["category_id"],
        json!(category)
    );

    let cleared = server
        .post(
            "/api/v1/transactions/bulk-update",
            json!({ "group_ids": [groups[0]], "category_id": null }),
            &auth,
        )
        .await;
    assert_eq!(
        cleared.body["data"]["updated"][0]["splits"][0]["category_id"],
        Value::Null
    );

    let nothing = server
        .post(
            "/api/v1/transactions/bulk-update",
            json!({ "group_ids": groups }),
            &auth,
        )
        .await;
    assert_eq!(nothing.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(nothing.body["error"]["details"][0]["field"], "changes");

    let unknown = "0190f5c3-7a2b-7c00-8000-000000000042";
    let missing = server
        .post(
            "/api/v1/transactions/bulk-delete",
            json!({ "group_ids": [groups[0], unknown] }),
            &auth,
        )
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);

    let deleted = server
        .post(
            "/api/v1/transactions/bulk-delete",
            json!({ "group_ids": groups }),
            &auth,
        )
        .await;
    assert_eq!(deleted.status, StatusCode::OK, "{}", deleted.body);
    assert_eq!(deleted.body["data"]["deleted"], 2);
    let list = server.get("/api/v1/transactions", &auth).await;
    assert_eq!(list.body["data"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn bulk_endpoints_need_a_login() {
    let server = server().await;
    let body = json!({ "group_ids": [] });
    for path in [
        "/api/v1/transactions/bulk-update",
        "/api/v1/transactions/bulk-delete",
    ] {
        let response = server.post(path, body.clone(), &Auth::None).await;
        assert_eq!(response.status, StatusCode::UNAUTHORIZED, "{path}");
    }
}

#[tokio::test]
async fn attention_counts_what_needs_a_decision() {
    let server = server().await;
    let auth = Auth::Cookie(server.setup_and_login().await);
    seed(&server, &auth).await;

    let response = server.get("/api/v1/attention", &auth).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let data = &response.body["data"];
    assert_eq!(data["total"], 2);
    assert_eq!(data["uncategorised"]["count"], 2);
    assert_eq!(data["uncategorised"]["from"], "2026-08-15");
    assert_eq!(data["overdue_bills"], json!([]));

    let bad_scope = server.get("/api/v1/attention?scope=nobody", &auth).await;
    assert_eq!(bad_scope.status, StatusCode::UNPROCESSABLE_ENTITY);
    let anonymous = server.get("/api/v1/attention", &Auth::None).await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
}
