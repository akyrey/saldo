#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

//! `/quick-capture` (Phase 15) over HTTP: a Shortcut with a personal access
//! token, the app's preview, and a receipt photo as a multipart form.

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};

const BOUNDARY: &str = "saldo-capture-boundary";

async fn household() -> (TestServer, Auth, Auth) {
    let server = server().await;
    let cookie = Auth::Cookie(server.setup_and_login().await);
    let created = server
        .post(
            "/api/v1/auth/tokens",
            json!({ "name": "shortcut" }),
            &cookie,
        )
        .await;
    let bearer = Auth::Bearer(created.body["data"]["token"].as_str().unwrap().to_string());
    let account = server
        .post(
            "/api/v1/accounts",
            json!({ "name": "Satispay", "type": "asset" }),
            &cookie,
        )
        .await;
    assert_eq!(account.status, StatusCode::CREATED);
    (server, cookie, bearer)
}

#[tokio::test]
async fn a_shortcut_books_a_line_with_a_token() {
    let (server, _, bearer) = household().await;
    let saved = server
        .post(
            "/api/v1/quick-capture",
            json!({ "text": "4,50 caffè satispay" }),
            &bearer,
        )
        .await;
    assert_eq!(saved.status, StatusCode::CREATED, "{}", saved.body);
    let split = &saved.body["data"]["splits"][0];
    assert_eq!(split["amount"], "4.50");
    assert_eq!(split["kind"], "withdrawal");
    assert_eq!(split["meta"]["captured"], "quick_capture");

    // Next time the payee is known and the account comes from history.
    let wallet = server
        .post(
            "/api/v1/quick-capture/preview",
            json!({ "amount": "€3,20", "payee": "CAFFÈ" }),
            &bearer,
        )
        .await;
    assert_eq!(wallet.status, StatusCode::OK, "{}", wallet.body);
    let proposal = &wallet.body["data"];
    assert_eq!(proposal["account"]["name"], "Satispay");
    assert_eq!(proposal["payee"]["name"], "caffè");
    assert!(proposal["payee"]["id"].is_string());
}

#[tokio::test]
async fn unreadable_lines_are_422_naming_the_field() {
    let (server, cookie, _) = household().await;
    let response = server
        .post(
            "/api/v1/quick-capture/preview",
            json!({ "text": "caffè" }),
            &cookie,
        )
        .await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        response.body["error"]["details"][0]["field"], "text",
        "{}",
        response.body
    );
    let anonymous = server
        .post(
            "/api/v1/quick-capture",
            json!({ "text": "1 x" }),
            &Auth::None,
        )
        .await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_photo_is_attached_to_the_new_transaction() {
    let (server, cookie, _) = household().await;
    let mut body = Vec::new();
    for (name, value) in [("text", "12 Farmacia satispay"), ("date", "2026-11-10")] {
        body.extend(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .bytes(),
        );
    }
    body.extend(format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"r.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n").bytes());
    body.extend_from_slice(&[0xFF, 0xD8, 0xFF, 0xE0]);
    body.extend(format!("\r\n--{BOUNDARY}--\r\n").bytes());
    let content_type = format!("multipart/form-data; boundary={BOUNDARY}");
    let saved = server
        .send_raw(
            Method::POST,
            "/api/v1/quick-capture/with-photo",
            &content_type,
            body,
            &cookie,
        )
        .await;
    assert_eq!(saved.status, StatusCode::CREATED, "{}", saved.body);
    let split: &Value = &saved.body["data"]["splits"][0];
    assert_eq!(split["date"], "2026-11-10");
    let id = split["id"].as_str().unwrap();
    let files = server
        .get(
            &format!("/api/v1/attachments?attachable_type=split&attachable_id={id}"),
            &cookie,
        )
        .await;
    assert_eq!(files.body["data"][0]["filename"], "r.jpg");
}
