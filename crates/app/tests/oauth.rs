#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

//! OAuth for MCP clients (Phase 15): registration, codes with PKCE,
//! refresh rotation, expiry and disconnecting.

mod common;

use chrono::TimeDelta;
use common::*;
use saldo_app::error::AppError;
use saldo_app::identity::oauth::{
    AuthorizeRequest, ClientView, MAX_CLIENTS, NewClient, OAuthError,
};

const CALLBACK: &str = "https://claude.ai/api/mcp/auth_callback";
// RFC 7636, appendix B.
const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";

async fn register(test: &TestApp) -> ClientView {
    test.app
        .identity
        .register_client(NewClient {
            name: Some("Claude".into()),
            redirect_uris: vec![CALLBACK.into()],
        })
        .await
        .unwrap()
}

fn request(client: &ClientView) -> AuthorizeRequest {
    AuthorizeRequest {
        response_type: "code".into(),
        client_id: client.client_id.clone(),
        redirect_uri: CALLBACK.into(),
        code_challenge: CHALLENGE.into(),
        code_challenge_method: "S256".into(),
        scope: Some("mcp".into()),
    }
}

fn code_of(error: OAuthError) -> &'static str {
    error.code()
}

#[tokio::test]
async fn the_full_flow_gives_tokens_that_only_mcp_accepts() {
    let (test, setup) = with_household().await;
    let client = register(&test).await;
    let identity = &test.app.identity;
    assert_eq!(
        identity
            .check_authorization(&request(&client))
            .await
            .unwrap()
            .name,
        "Claude"
    );
    let code = identity
        .approve_authorization(&setup.ctx, &request(&client))
        .await
        .unwrap();

    let tokens = identity
        .exchange_code(&client.client_id, &code, CALLBACK, VERIFIER)
        .await
        .unwrap();
    assert_eq!((tokens.expires_in, tokens.scope.as_str()), (3600, "mcp"));
    let caller = identity
        .authenticate_oauth(&tokens.access_token)
        .await
        .unwrap();
    assert_eq!(caller.ctx.household_id, setup.ctx.household_id);
    assert!(
        matches!(
            identity.authenticate(&tokens.access_token).await,
            Err(AppError::Unauthorized)
        ),
        "the REST API refuses OAuth tokens"
    );

    // A code works once.
    let again = identity
        .exchange_code(&client.client_id, &code, CALLBACK, VERIFIER)
        .await;
    assert_eq!(code_of(again.unwrap_err()), "invalid_grant");

    let grants = identity.list_grants(&setup.ctx).await.unwrap();
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].client_name, "Claude");
}

#[tokio::test]
async fn pkce_client_and_redirect_must_match() {
    let (test, setup) = with_household().await;
    let client = register(&test).await;
    let identity = &test.app.identity;
    let asked = request(&client);
    let approve = || identity.approve_authorization(&setup.ctx, &asked);

    let code = approve().await.unwrap();
    let wrong_verifier = identity
        .exchange_code(&client.client_id, &code, CALLBACK, "x")
        .await;
    assert_eq!(code_of(wrong_verifier.unwrap_err()), "invalid_grant");
    let burnt = identity
        .exchange_code(&client.client_id, &code, CALLBACK, VERIFIER)
        .await;
    assert!(burnt.is_err(), "a failed attempt uses the code up");

    let code = approve().await.unwrap();
    let other_redirect = identity
        .exchange_code(
            &client.client_id,
            &code,
            "https://claude.ai/other",
            VERIFIER,
        )
        .await;
    assert!(other_redirect.is_err());
    let code = approve().await.unwrap();
    assert!(
        identity
            .exchange_code("someone-else", &code, CALLBACK, VERIFIER)
            .await
            .is_err()
    );

    let mut bad = request(&client);
    bad.redirect_uri = "https://evil.example/cb".into();
    assert_eq!(
        code_of(identity.check_authorization(&bad).await.unwrap_err()),
        "invalid_redirect_uri"
    );
    let mut plain = request(&client);
    plain.code_challenge_method = "plain".into();
    assert_eq!(
        code_of(identity.check_authorization(&plain).await.unwrap_err()),
        "invalid_request"
    );
    let mut scope = request(&client);
    scope.scope = Some("admin".into());
    assert_eq!(
        code_of(identity.check_authorization(&scope).await.unwrap_err()),
        "invalid_scope"
    );
    let mut unknown = request(&client);
    unknown.client_id = "nope".into();
    assert_eq!(
        code_of(identity.check_authorization(&unknown).await.unwrap_err()),
        "invalid_client"
    );
}

#[tokio::test]
async fn codes_and_access_tokens_expire_and_refresh_rotates() {
    let (test, setup) = with_household().await;
    let client = register(&test).await;
    let identity = &test.app.identity;

    let late = identity
        .approve_authorization(&setup.ctx, &request(&client))
        .await
        .unwrap();
    test.clock.advance(TimeDelta::minutes(6));
    assert!(
        identity
            .exchange_code(&client.client_id, &late, CALLBACK, VERIFIER)
            .await
            .is_err()
    );

    let code = identity
        .approve_authorization(&setup.ctx, &request(&client))
        .await
        .unwrap();
    let first = identity
        .exchange_code(&client.client_id, &code, CALLBACK, VERIFIER)
        .await
        .unwrap();
    test.clock.advance(TimeDelta::minutes(61));
    assert!(
        identity
            .authenticate_oauth(&first.access_token)
            .await
            .is_err(),
        "expired"
    );

    let second = identity
        .refresh_grant(&client.client_id, &first.refresh_token)
        .await
        .unwrap();
    assert!(
        identity
            .authenticate_oauth(&second.access_token)
            .await
            .is_ok()
    );
    let reused = identity
        .refresh_grant(&client.client_id, &first.refresh_token)
        .await;
    assert_eq!(code_of(reused.unwrap_err()), "invalid_grant", "rotated");
    assert!(
        identity
            .refresh_grant("other", &second.refresh_token)
            .await
            .is_err()
    );

    test.clock.advance(TimeDelta::days(61));
    assert!(
        identity
            .refresh_grant(&client.client_id, &second.refresh_token)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn disconnecting_and_leaving_the_household_lock_the_app_out() {
    let (test, setup) = with_household().await;
    let member = add_member(&test, &setup.ctx, "partner@example.com").await;
    let client = register(&test).await;
    let identity = &test.app.identity;
    let connect = async |ctx| {
        let code = identity
            .approve_authorization(ctx, &request(&client))
            .await
            .unwrap();
        identity
            .exchange_code(&client.client_id, &code, CALLBACK, VERIFIER)
            .await
            .unwrap()
    };
    let owner_tokens = connect(&setup.ctx).await;
    let member_tokens = connect(&member).await;

    let grant = identity.list_grants(&setup.ctx).await.unwrap()[0]
        .id
        .clone();
    assert!(matches!(
        identity.revoke_grant(&member, &grant).await,
        Err(AppError::NotFound)
    ));
    identity.revoke_grant(&setup.ctx, &grant).await.unwrap();
    assert!(
        identity
            .authenticate_oauth(&owner_tokens.access_token)
            .await
            .is_err()
    );
    assert!(
        identity
            .refresh_grant(&client.client_id, &owner_tokens.refresh_token)
            .await
            .is_err()
    );

    sqlx::query("DELETE FROM household_members WHERE user_id = ?")
        .bind(member.user_id.to_string())
        .execute(&test.app.pool)
        .await
        .unwrap();
    assert!(
        identity
            .authenticate_oauth(&member_tokens.access_token)
            .await
            .is_err()
    );
    assert!(
        identity
            .refresh_grant(&client.client_id, &member_tokens.refresh_token)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn registrations_are_checked_and_capped() {
    let test = test_app().await;
    let identity = &test.app.identity;
    let bad = identity
        .register_client(NewClient {
            name: None,
            redirect_uris: vec!["http://evil.example".into()],
        })
        .await;
    assert_eq!(code_of(bad.unwrap_err()), "invalid_redirect_uri");
    let none = identity.register_client(NewClient::default()).await;
    assert_eq!(code_of(none.unwrap_err()), "invalid_redirect_uri");

    for _ in 0..MAX_CLIENTS {
        register(&test).await;
    }
    let full = identity
        .register_client(NewClient {
            name: None,
            redirect_uris: vec![CALLBACK.into()],
        })
        .await;
    assert_eq!(code_of(full.unwrap_err()), "temporarily_unavailable");
    // An hour later the unused ones are cleared away.
    test.clock.advance(TimeDelta::minutes(61));
    assert!(
        identity
            .register_client(NewClient {
                name: None,
                redirect_uris: vec![CALLBACK.into()]
            })
            .await
            .is_ok()
    );
    assert_eq!(count(&test, "oauth_clients").await, 1);
}

#[tokio::test]
async fn a_disconnected_client_is_forgotten_an_hour_later() {
    let (test, setup) = with_household().await;
    let client = register(&test).await;
    let identity = &test.app.identity;
    let code = identity
        .approve_authorization(&setup.ctx, &request(&client))
        .await
        .unwrap();
    identity
        .exchange_code(&client.client_id, &code, CALLBACK, VERIFIER)
        .await
        .unwrap();
    test.clock.advance(TimeDelta::hours(2));
    register(&test).await;
    assert_eq!(count(&test, "oauth_clients").await, 2, "connected: kept");

    let grant = identity.list_grants(&setup.ctx).await.unwrap()[0]
        .id
        .clone();
    identity.revoke_grant(&setup.ctx, &grant).await.unwrap();
    test.clock.advance(TimeDelta::hours(2));
    register(&test).await;
    assert_eq!(
        count(&test, "oauth_clients").await,
        1,
        "both old ones are gone"
    );
}
