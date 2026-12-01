#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};

async fn id_of(server: &TestServer, auth: &Auth, body: Value) -> String {
    let created = server.post("/api/v1/accounts", body, auth).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    created.body["data"]["id"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn a_plan_splits_new_withdrawals_over_the_api() {
    let server = server().await;
    let auth = Auth::Bearer(server.setup_and_login().await);
    let vouchers = id_of(
        &server,
        &auth,
        json!({ "name": "Meal vouchers", "type": "asset" }),
    )
    .await;
    let satispay = id_of(
        &server,
        &auth,
        json!({ "name": "Satispay", "type": "asset" }),
    )
    .await;
    let employer = id_of(
        &server,
        &auth,
        json!({ "name": "Employer", "type": "revenue" }),
    )
    .await;
    let bar = id_of(&server, &auth, json!({ "name": "Bar", "type": "expense" })).await;
    let topup = json!({ "splits": [{ "date": "2026-11-01", "description": "Vouchers",
        "source_id": employer, "destination_id": vouchers, "amount": "80.00" }] });
    let topped = server.post("/api/v1/transactions", topup, &auth).await;
    assert_eq!(topped.status, StatusCode::CREATED, "{}", topped.body);

    let path = format!("/api/v1/accounts/{vouchers}/meal-vouchers");
    let plan =
        json!({ "face_values": ["10.00"], "remainder_account_id": satispay, "max_per_payment": 8 });
    let created = server
        .send(Method::PUT, &path, Some(plan.clone()), &auth)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    assert_eq!(created.body["data"]["face_values"], json!(["10.00"]));
    assert_eq!(created.body["data"]["counts_vouchers"], false);
    let replaced = server.send(Method::PUT, &path, Some(plan), &auth).await;
    assert_eq!(replaced.status, StatusCode::OK);
    assert_eq!(
        server.get(&path, &auth).await.body["data"]["max_per_payment"],
        8
    );

    let lunch = json!({ "splits": [{ "date": "2026-11-13", "description": "Lunch",
        "source_id": vouchers, "destination_id": bar, "amount": "14.00" }] });
    let paid = server.post("/api/v1/transactions", lunch, &auth).await;
    assert_eq!(paid.status, StatusCode::CREATED, "{}", paid.body);
    let splits = paid.body["data"]["splits"].as_array().unwrap();
    assert_eq!(splits.len(), 2);
    assert_eq!(splits[0]["amount"], "10.00");
    assert_eq!(splits[1]["source_account_id"], satispay.as_str());
    assert_eq!(splits[1]["amount"], "4.00");

    let bad = json!({ "face_values": [], "remainder_account_id": satispay });
    let refused = server.send(Method::PUT, &path, Some(bad), &auth).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    let deleted = server.send(Method::DELETE, &path, None, &auth).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    assert_eq!(server.get(&path, &auth).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        server.get(&path, &Auth::None).await.status,
        StatusCode::UNAUTHORIZED
    );
}
