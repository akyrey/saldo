#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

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

#[tokio::test]
async fn every_report_answers_with_its_range() {
    let server = server().await;
    let auth = Auth::Bearer(server.setup_and_login().await);
    let checking = create(
        &server,
        &auth,
        "/api/v1/accounts",
        json!({ "name": "Checking", "type": "asset" }),
    )
    .await;
    let shop = create(
        &server,
        &auth,
        "/api/v1/accounts",
        json!({ "name": "Shop", "type": "expense" }),
    )
    .await;
    create(
        &server,
        &auth,
        "/api/v1/transactions",
        json!({ "splits": [{
        "date": "2026-11-05", "description": "food", "source_id": checking["id"],
        "destination_id": shop["id"], "amount": "12.30"
    }] }),
    )
    .await;

    for report in [
        "net-worth",
        "cash-flow",
        "by-category",
        "by-tag",
        "budget-vs-actual",
    ] {
        let path = format!(
            "/api/v1/reports/{report}?from=2026-11-01&to=2026-11-30&interval=week&scope=mine"
        );
        let response = server.get(&path, &auth).await;
        assert_eq!(
            response.status,
            StatusCode::OK,
            "{report}: {}",
            response.body
        );
        assert_eq!(
            response.body["data"]["range"]["interval"], "week",
            "{report}"
        );
    }
    let flow = server
        .get(
            "/api/v1/reports/cash-flow?from=2026-11-01&to=2026-11-30",
            &auth,
        )
        .await;
    assert_eq!(flow.body["data"]["currencies"][0]["expenses"], "12.30");
    assert_eq!(flow.body["data"]["range"]["interval"], "month");

    for bad in [
        "/api/v1/reports/cash-flow?from=2026-11-01",
        "/api/v1/reports/cash-flow?from=2026-11-01&to=2026-11-30&interval=hour",
        "/api/v1/reports/cash-flow?from=2026-11-30&to=2026-11-01",
        "/api/v1/reports/cash-flow?from=2010-01-01&to=2026-11-01&interval=day",
        "/api/v1/reports/cash-flow?from=2026-11-01&to=2026-11-30&scope=nobody",
    ] {
        let status = server.get(bad, &auth).await.status;
        assert!(
            status == StatusCode::UNPROCESSABLE_ENTITY || status == StatusCode::BAD_REQUEST,
            "{bad}: {status}"
        );
    }
}

#[tokio::test]
async fn flow_reports_take_the_transaction_filters() {
    let server = server().await;
    let auth = Auth::Bearer(server.setup_and_login().await);
    let checking = create(
        &server,
        &auth,
        "/api/v1/accounts",
        json!({ "name": "Checking", "type": "asset" }),
    )
    .await;
    let shop = create(
        &server,
        &auth,
        "/api/v1/accounts",
        json!({ "name": "Shop", "type": "expense" }),
    )
    .await;
    let food = create(
        &server,
        &auth,
        "/api/v1/categories",
        json!({ "name": "Food" }),
    )
    .await;
    create(
        &server,
        &auth,
        "/api/v1/transactions",
        json!({ "splits": [
            { "date": "2026-11-05", "description": "bread", "source_id": checking["id"],
              "destination_id": shop["id"], "amount": "12.30", "category_id": food["id"] },
            { "date": "2026-11-05", "description": "lamp", "source_id": checking["id"],
              "destination_id": shop["id"], "amount": "40.00" }
        ] }),
    )
    .await;
    let span = "from=2026-11-01&to=2026-11-30";
    let expenses = |body: &Value| body["data"]["currencies"][0]["expenses"].clone();

    let food_id = food["id"].as_str().unwrap();
    let filtered = [
        (format!("category_id={food_id}"), "12.30"),
        ("category_id=none".to_string(), "40.00"),
        ("q=lamp".to_string(), "40.00"),
        ("amount_min=20".to_string(), "40.00"),
    ];
    for (filter, want) in filtered {
        let path = format!("/api/v1/reports/cash-flow?{span}&{filter}");
        let response = server.get(&path, &auth).await;
        assert_eq!(
            response.status,
            StatusCode::OK,
            "{filter}: {}",
            response.body
        );
        assert_eq!(expenses(&response.body), want, "{filter}");
    }

    for report in ["by-category", "by-tag", "by-counterparty"] {
        let path = format!("/api/v1/reports/{report}?{span}&q=bread");
        let response = server.get(&path, &auth).await;
        assert_eq!(
            response.status,
            StatusCode::OK,
            "{report}: {}",
            response.body
        );
        let items = &response.body["data"]["currencies"][0]["items"];
        assert_eq!(items[0]["expenses"], "12.30", "{report}");
    }

    for bad in [
        "category_id=food",
        "budget_id=nope",
        "account_id=nope",
        "amount_min=abc",
        "amount_min=50&amount_max=10",
        "currency=XXX&amount_min=1",
    ] {
        let path = format!("/api/v1/reports/cash-flow?{span}&{bad}");
        let status = server.get(&path, &auth).await.status;
        assert!(
            status == StatusCode::UNPROCESSABLE_ENTITY || status == StatusCode::BAD_REQUEST,
            "{bad}: {status}"
        );
    }
}

#[tokio::test]
async fn the_forecast_projects_from_today() {
    let server = server().await;
    let auth = Auth::Bearer(server.setup_and_login().await);
    let checking = create(
        &server,
        &auth,
        "/api/v1/accounts",
        json!({ "name": "Checking", "type": "asset" }),
    )
    .await;
    let shop = create(
        &server,
        &auth,
        "/api/v1/accounts",
        json!({ "name": "Shop", "type": "expense" }),
    )
    .await;
    // Today is 2026-11-13; the 20th is still ahead.
    create(
        &server,
        &auth,
        "/api/v1/transactions",
        json!({ "splits": [{
        "date": "2026-11-20", "description": "tv", "source_id": checking["id"],
        "destination_id": shop["id"], "amount": "400.00"
    }] }),
    )
    .await;

    let path = format!(
        "/api/v1/reports/forecast?to=2026-12-31&account_id={}",
        checking["id"].as_str().unwrap()
    );
    let response = server.get(&path, &auth).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let data = &response.body["data"];
    assert_eq!(data["range"]["from"], "2026-11-13");
    assert_eq!(data["range"]["interval"], "week");
    let eur = &data["currencies"][0];
    assert_eq!(eur["start_balance"], "0.00");
    assert_eq!(eur["lowest"]["date"], "2026-11-20");
    assert_eq!(eur["lowest"]["balance"], "-400.00");
    assert_eq!(eur["items"][0]["source"], "transaction");

    for bad in [
        "/api/v1/reports/forecast",
        "/api/v1/reports/forecast?to=2026-11-01",
        "/api/v1/reports/forecast?to=2026-12-31&interval=year",
        "/api/v1/reports/forecast?to=2030-01-01",
    ] {
        let status = server.get(bad, &auth).await.status;
        assert!(
            status == StatusCode::UNPROCESSABLE_ENTITY || status == StatusCode::BAD_REQUEST,
            "{bad}: {status}"
        );
    }
}

#[tokio::test]
async fn trend_reports_answer_and_check_their_parameters() {
    let server = server().await;
    let auth = Auth::Bearer(server.setup_and_login().await);
    let ok = [
        "/api/v1/reports/by-counterparty?from=2026-01-01&to=2026-12-31",
        "/api/v1/reports/year-over-year",
        "/api/v1/reports/year-over-year?years=5&metric=savings&category_id=none",
        "/api/v1/reports/category-averages?months=6",
    ];
    for path in ok {
        let response = server.get(path, &auth).await;
        assert_eq!(response.status, StatusCode::OK, "{path}: {}", response.body);
    }
    let cash_flow = server
        .get(
            "/api/v1/reports/cash-flow?from=2026-01-01&to=2026-01-31",
            &auth,
        )
        .await;
    assert!(cash_flow.body["data"]["currencies"].is_array());
    let bad = [
        "/api/v1/reports/year-over-year?years=9",
        "/api/v1/reports/year-over-year?metric=profit",
        "/api/v1/reports/year-over-year?category_id=food",
        "/api/v1/reports/category-averages?months=1",
    ];
    for path in bad {
        let response = server.get(path, &auth).await;
        assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
    }
}
