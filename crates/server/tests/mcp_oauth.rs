#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

//! OAuth for MCP clients over HTTP (Phase 15): what claude.ai does, from
//! the first 401 to refreshing and being disconnected.

mod common;

use axum::http::{Method, StatusCode, header};
use common::*;
use serde_json::{Value, json};

const CALLBACK: &str = "https://claude.ai/api/mcp/auth_callback";
const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
const LIST_TOOLS: &str = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;

fn encode(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes()).collect()
}

async fn form(server: &TestServer, path: &str, pairs: &[(&str, &str)]) -> Response {
    let body = pairs
        .iter()
        .map(|(k, v)| format!("{k}={}", encode(v)))
        .collect::<Vec<_>>()
        .join("&");
    server
        .send_raw(
            Method::POST,
            path,
            "application/x-www-form-urlencoded",
            body.into_bytes(),
            &Auth::None,
        )
        .await
}

fn query(client_id: &str) -> String {
    format!(
        "response_type=code&client_id={client_id}&redirect_uri={}&code_challenge={CHALLENGE}\
         &code_challenge_method=S256&scope=mcp&state=xyz&resource={}",
        encode(CALLBACK),
        encode(&format!("{ORIGIN}/api/v1/mcp")),
    )
}

/// The value of query parameter `name` in `url`.
fn param(url: &str, name: &str) -> Option<String> {
    url::Url::parse(url)
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}

async fn mcp(server: &TestServer, token: &str) -> Response {
    let body: Value = serde_json::from_str(LIST_TOOLS).unwrap();
    server
        .post("/api/v1/mcp", body, &Auth::Bearer(token.into()))
        .await
}

#[tokio::test]
async fn a_connector_discovers_registers_logs_in_and_refreshes() {
    let server = server().await;
    let cookie = Auth::Cookie(server.setup_and_login().await);

    // 1. No token: the 401 says where to look.
    let refused = server
        .post(
            "/api/v1/mcp",
            serde_json::from_str(LIST_TOOLS).unwrap(),
            &Auth::None,
        )
        .await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
    let challenge = refused.headers[header::WWW_AUTHENTICATE].to_str().unwrap();
    let metadata_url = format!("{ORIGIN}/.well-known/oauth-protected-resource/api/v1/mcp");
    assert!(challenge.contains(&metadata_url), "{challenge}");

    // 2. Discovery.
    let resource = server
        .get(
            "/.well-known/oauth-protected-resource/api/v1/mcp",
            &Auth::None,
        )
        .await;
    assert_eq!(resource.body["resource"], format!("{ORIGIN}/api/v1/mcp"));
    assert_eq!(resource.body["authorization_servers"][0], ORIGIN);
    let issuer = server
        .get("/.well-known/oauth-authorization-server", &Auth::None)
        .await;
    assert_eq!(
        issuer.body["code_challenge_methods_supported"],
        json!(["S256"])
    );
    assert_eq!(
        issuer.body["authorization_endpoint"],
        format!("{ORIGIN}/oauth/authorize")
    );

    // 3. Registration.
    let registered = server
        .post(
            "/api/v1/oauth/register",
            json!({ "client_name": "Claude", "redirect_uris": [CALLBACK],
                    "token_endpoint_auth_method": "none" }),
            &Auth::None,
        )
        .await;
    assert_eq!(
        registered.status,
        StatusCode::CREATED,
        "{}",
        registered.body
    );
    let client_id = registered.body["client_id"].as_str().unwrap().to_string();

    // 4. The consent screen, then "Allow".
    let shown = server
        .get(
            &format!("/api/v1/oauth/authorize?{}", query(&client_id)),
            &cookie,
        )
        .await;
    assert_eq!(shown.status, StatusCode::OK, "{}", shown.body);
    assert_eq!(shown.body["data"]["client_name"], "Claude");
    assert_eq!(shown.body["data"]["redirect_host"], "claude.ai");
    let params: Value = serde_json::from_str(&format!(
        r#"{{"response_type":"code","client_id":"{client_id}","redirect_uri":"{CALLBACK}",
            "code_challenge":"{CHALLENGE}","code_challenge_method":"S256","scope":"mcp",
            "state":"xyz","approve":true}}"#
    ))
    .unwrap();
    let decided = server
        .post("/api/v1/oauth/authorize", params, &cookie)
        .await;
    assert_eq!(decided.status, StatusCode::OK, "{}", decided.body);
    let redirect = decided.body["data"]["redirect_to"].as_str().unwrap();
    assert!(redirect.starts_with(CALLBACK));
    assert_eq!(param(redirect, "state").as_deref(), Some("xyz"));
    assert_eq!(param(redirect, "iss").as_deref(), Some(ORIGIN));
    let code = param(redirect, "code").unwrap();

    // 5. Tokens.
    let tokens = form(
        &server,
        "/api/v1/oauth/token",
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", CALLBACK),
            ("client_id", &client_id),
            ("code_verifier", VERIFIER),
            ("resource", &format!("{ORIGIN}/api/v1/mcp")),
        ],
    )
    .await;
    assert_eq!(tokens.status, StatusCode::OK, "{}", tokens.body);
    assert_eq!(tokens.headers[header::CACHE_CONTROL], "no-store");
    let access = tokens.body["access_token"].as_str().unwrap().to_string();
    let refresh = tokens.body["refresh_token"].as_str().unwrap().to_string();

    // 6. MCP answers; the REST API does not take the token.
    let listed = mcp(&server, &access).await;
    assert_eq!(listed.status, StatusCode::OK);
    assert!(listed.body["result"]["tools"].is_array());
    let rest = server
        .get("/api/v1/accounts", &Auth::Bearer(access.clone()))
        .await;
    assert_eq!(rest.status, StatusCode::UNAUTHORIZED);

    // 7. Refresh rotates.
    let renewed = form(
        &server,
        "/api/v1/oauth/token",
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh),
            ("client_id", &client_id),
        ],
    )
    .await;
    assert_eq!(renewed.status, StatusCode::OK, "{}", renewed.body);
    let access = renewed.body["access_token"].as_str().unwrap().to_string();
    let reused = form(
        &server,
        "/api/v1/oauth/token",
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh),
            ("client_id", &client_id),
        ],
    )
    .await;
    assert_eq!(reused.status, StatusCode::BAD_REQUEST);
    assert_eq!(reused.body["error"], "invalid_grant");

    // 8. Disconnecting in Saldo locks it out.
    let grants = server.get("/api/v1/oauth/grants", &cookie).await;
    assert_eq!(grants.body["data"][0]["client_name"], "Claude");
    let id = grants.body["data"][0]["id"].as_str().unwrap();
    let removed = server
        .send(
            Method::DELETE,
            &format!("/api/v1/oauth/grants/{id}"),
            None,
            &cookie,
        )
        .await;
    assert_eq!(removed.status, StatusCode::NO_CONTENT);
    assert_eq!(mcp(&server, &access).await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn bad_requests_are_shown_or_refused() {
    let server = server().await;
    let cookie = Auth::Cookie(server.setup_and_login().await);
    let created = server
        .post("/api/v1/auth/tokens", json!({ "name": "script" }), &cookie)
        .await;
    let bearer = Auth::Bearer(created.body["data"]["token"].as_str().unwrap().to_string());

    let bad_uri = server
        .post(
            "/api/v1/oauth/register",
            json!({ "redirect_uris": ["http://evil.example/cb"] }),
            &Auth::None,
        )
        .await;
    assert_eq!(bad_uri.status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_uri.body["error"], "invalid_redirect_uri");

    let registered = server
        .post(
            "/api/v1/oauth/register",
            json!({ "redirect_uris": [CALLBACK] }),
            &Auth::None,
        )
        .await;
    let client_id = registered.body["client_id"].as_str().unwrap().to_string();
    let elsewhere =
        query(&client_id).replace(&encode(CALLBACK), &encode("https://evil.example/cb"));
    let shown = server
        .get(&format!("/api/v1/oauth/authorize?{elsewhere}"), &cookie)
        .await;
    assert_eq!(shown.status, StatusCode::UNPROCESSABLE_ENTITY);
    let other_resource =
        query(&client_id).replace("resource=", "resource=https%3A%2F%2Fother.example");
    let shown = server
        .get(
            &format!("/api/v1/oauth/authorize?{other_resource}"),
            &cookie,
        )
        .await;
    assert_eq!(shown.status, StatusCode::UNPROCESSABLE_ENTITY);

    // A personal access token cannot approve on the member's behalf.
    let params = json!({ "response_type": "code", "client_id": client_id, "redirect_uri": CALLBACK,
        "code_challenge": CHALLENGE, "code_challenge_method": "S256", "approve": true });
    let scripted = server
        .post("/api/v1/oauth/authorize", params.clone(), &bearer)
        .await;
    assert_eq!(scripted.status, StatusCode::FORBIDDEN);
    // Refusing sends the client an error, not a code.
    let mut refusal = params;
    refusal["approve"] = json!(false);
    let refused = server
        .post("/api/v1/oauth/authorize", refusal, &cookie)
        .await;
    let redirect = refused.body["data"]["redirect_to"].as_str().unwrap();
    assert_eq!(param(redirect, "error").as_deref(), Some("access_denied"));
    assert_eq!(param(redirect, "code"), None);

    let unknown_grant = form(
        &server,
        "/api/v1/oauth/token",
        &[("grant_type", "password")],
    )
    .await;
    assert_eq!(unknown_grant.body["error"], "invalid_request");

    // Personal access tokens keep working on MCP.
    let Auth::Bearer(token) = &bearer else {
        unreachable!()
    };
    assert_eq!(mcp(&server, token).await.status, StatusCode::OK);
}
