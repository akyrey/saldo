#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

//! `POST /categories/merge`.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;

async fn create_category(server: &TestServer, auth: &Auth, name: &str) -> String {
    let response = server
        .post("/api/v1/categories", json!({ "name": name }), auth)
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    response.body["data"]["id"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn merging_keeps_the_target_and_deletes_the_sources() {
    let server = server().await;
    let auth = Auth::Cookie(server.setup_and_login().await);
    let food = create_category(&server, &auth, "Food").await;
    let groceries = create_category(&server, &auth, "Groceries").await;
    let snacks = create_category(&server, &auth, "Snacks").await;

    let merged = server
        .post(
            "/api/v1/categories/merge",
            json!({ "into": food, "sources": [groceries, snacks] }),
            &auth,
        )
        .await;

    assert_eq!(merged.status, StatusCode::OK, "{}", merged.body);
    assert_eq!(merged.body["data"]["category"]["id"], json!(food));
    assert_eq!(merged.body["data"]["category"]["name"], json!("Food"));
    assert_eq!(merged.body["data"]["splits_moved"], json!(0));
    for gone in [&groceries, &snacks] {
        let response = server
            .get(&format!("/api/v1/categories/{gone}"), &auth)
            .await;
        assert_eq!(response.status, StatusCode::NOT_FOUND);
    }
}

#[tokio::test]
async fn bad_merges_are_refused() {
    let server = server().await;
    let auth = Auth::Cookie(server.setup_and_login().await);
    let food = create_category(&server, &auth, "Food").await;
    let unknown = uuid::Uuid::new_v4().to_string();
    for (body, status) in [
        (
            json!({ "into": food, "sources": [] }),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            json!({ "into": food, "sources": [food] }),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            json!({ "into": food, "sources": [unknown] }),
            StatusCode::NOT_FOUND,
        ),
        (
            json!({ "into": "nope", "sources": [] }),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let response = server
            .post("/api/v1/categories/merge", body.clone(), &auth)
            .await;
        assert_eq!(response.status, status, "{body}: {}", response.body);
    }
    let anonymous = server
        .post(
            "/api/v1/categories/merge",
            json!({ "into": food, "sources": [] }),
            &Auth::None,
        )
        .await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
}
