//! OAuth for MCP clients (Phase 15 brief, decisions 6 to 10): the discovery
//! documents, client registration and the token endpoint. They speak the
//! OAuth RFCs' JSON (not Saldo's envelope), so they stay out of OpenAPI.
//! The consent screen's endpoints are in `routes/oauth.rs`.

use axum::extract::State;
use axum::extract::rejection::FormRejection;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use saldo_app::identity::oauth::{NewClient, OAUTH_SCOPE, OAuthError, TokenSet};
use serde::Deserialize;
use serde_json::{Value, json};
use tower_http::cors::{Any, CorsLayer};

use crate::auth::ClientIp;
use crate::state::AppState;

/// Where the MCP endpoint lives below the public URL.
pub const MCP_PATH: &str = "/api/v1/mcp";
const RESOURCE_METADATA_PATH: &str = "/.well-known/oauth-protected-resource";

/// The discovery documents, registration and token endpoints. Any web
/// origin may call them (browser-based MCP clients); no cookies are used.
pub fn router() -> Router<AppState> {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION]);
    Router::new()
        .route(RESOURCE_METADATA_PATH, get(resource_metadata))
        .route(
            &format!("{RESOURCE_METADATA_PATH}{MCP_PATH}"),
            get(resource_metadata),
        )
        .route(
            "/.well-known/oauth-authorization-server",
            get(server_metadata),
        )
        .route("/api/v1/oauth/register", post(register))
        .route("/api/v1/oauth/token", post(token))
        .layer(cors)
}

/// The `WWW-Authenticate` value of a 401 from the MCP endpoint: where a
/// client finds out how to get a token.
pub fn challenge(state: &AppState) -> String {
    let public = &state.config.public_url;
    format!(
        "Bearer resource_metadata=\"{public}{RESOURCE_METADATA_PATH}{MCP_PATH}\", scope=\"{OAUTH_SCOPE}\""
    )
}

/// The `resource` parameter (RFC 8707), when sent, must name this server's
/// MCP endpoint (or the server itself).
pub fn resource_ok(state: &AppState, resource: Option<&str>) -> bool {
    let Some(resource) = resource else {
        return true;
    };
    let public = &state.config.public_url;
    let resource = resource.trim_end_matches('/');
    resource == format!("{public}{MCP_PATH}") || resource == public.as_str()
}

/// RFC 9728: what this resource is and who issues its tokens.
async fn resource_metadata(State(state): State<AppState>) -> Json<Value> {
    let public = &state.config.public_url;
    Json(json!({
        "resource": format!("{public}{MCP_PATH}"),
        "authorization_servers": [public],
        "scopes_supported": [OAUTH_SCOPE],
        "bearer_methods_supported": ["header"],
        "resource_name": "Saldo",
    }))
}

/// RFC 8414: the authorization server's endpoints and abilities.
async fn server_metadata(State(state): State<AppState>) -> Json<Value> {
    let public = &state.config.public_url;
    Json(json!({
        "issuer": public,
        "authorization_endpoint": format!("{public}/oauth/authorize"),
        "token_endpoint": format!("{public}/api/v1/oauth/token"),
        "registration_endpoint": format!("{public}/api/v1/oauth/register"),
        "scopes_supported": [OAUTH_SCOPE],
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "token_endpoint_auth_methods_supported": ["none"],
        "code_challenge_methods_supported": ["S256"],
        "authorization_response_iss_parameter_supported": true,
    }))
}

#[derive(Debug, Deserialize)]
struct RegisterBody {
    client_name: Option<String>,
    #[serde(default)]
    redirect_uris: Vec<String>,
    token_endpoint_auth_method: Option<String>,
}

/// RFC 7591 Dynamic Client Registration, for public clients only. At most
/// 10 per IP every 15 minutes (behind a proxy: for everyone together).
async fn register(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    body: axum::body::Bytes,
) -> Response {
    let key = format!(
        "register:{}",
        ip.map(|ip| ip.to_string()).unwrap_or_default()
    );
    if !state
        .register_limiter
        .allow(&[key], std::time::Instant::now())
    {
        return oauth_error(&OAuthError::TooManyClients);
    }
    let Ok(body) = serde_json::from_slice::<RegisterBody>(&body) else {
        return oauth_error(&OAuthError::InvalidClientMetadata(
            "the body is not valid JSON".into(),
        ));
    };
    if body
        .token_endpoint_auth_method
        .as_deref()
        .is_some_and(|m| m != "none")
    {
        return oauth_error(&OAuthError::InvalidClientMetadata(
            "only public clients (token_endpoint_auth_method none) are supported".into(),
        ));
    }
    let input = NewClient {
        name: body.client_name,
        redirect_uris: body.redirect_uris,
    };
    match state.app.identity.register_client(input).await {
        Ok(client) => {
            let issued_at = chrono::DateTime::parse_from_rfc3339(&client.created_at)
                .map(|t| t.timestamp())
                .unwrap_or_default();
            let body = json!({
                "client_id": client.client_id,
                "client_id_issued_at": issued_at,
                "client_name": client.name,
                "redirect_uris": client.redirect_uris,
                "grant_types": ["authorization_code", "refresh_token"],
                "response_types": ["code"],
                "token_endpoint_auth_method": "none",
            });
            no_store(StatusCode::CREATED, body)
        }
        Err(error) => oauth_error(&error),
    }
}

#[derive(Debug, Deserialize)]
struct TokenForm {
    grant_type: Option<String>,
    code: Option<String>,
    redirect_uri: Option<String>,
    client_id: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
    resource: Option<String>,
}

/// The token endpoint (RFC 6749 section 3.2), form-encoded.
async fn token(
    State(state): State<AppState>,
    form: Result<Form<TokenForm>, FormRejection>,
) -> Response {
    let Ok(Form(form)) = form else {
        return oauth_error(&OAuthError::InvalidRequest(
            "send an application/x-www-form-urlencoded body".into(),
        ));
    };
    if !resource_ok(&state, form.resource.as_deref()) {
        return oauth_error(&OAuthError::InvalidRequest(
            "resource is not this server's MCP endpoint".into(),
        ));
    }
    let required = |value: Option<String>, name: &str| {
        value
            .filter(|v| !v.is_empty())
            .ok_or_else(|| OAuthError::InvalidRequest(format!("{name} is required")))
    };
    let identity = &state.app.identity;
    let result = async {
        let client_id = required(form.client_id, "client_id")?;
        match form.grant_type.as_deref() {
            Some("authorization_code") => {
                let code = required(form.code, "code")?;
                let redirect_uri = required(form.redirect_uri, "redirect_uri")?;
                let verifier = required(form.code_verifier, "code_verifier")?;
                identity
                    .exchange_code(&client_id, &code, &redirect_uri, &verifier)
                    .await
            }
            Some("refresh_token") => {
                let refresh = required(form.refresh_token, "refresh_token")?;
                identity.refresh_grant(&client_id, &refresh).await
            }
            _ => Err(OAuthError::InvalidRequest(
                "grant_type must be authorization_code or refresh_token".into(),
            )),
        }
    }
    .await;
    match result {
        Ok(tokens) => no_store(StatusCode::OK, token_body(&tokens)),
        Err(error) => oauth_error(&error),
    }
}

fn token_body(tokens: &TokenSet) -> Value {
    json!({
        "access_token": tokens.access_token,
        "token_type": "Bearer",
        "expires_in": tokens.expires_in,
        "refresh_token": tokens.refresh_token,
        "scope": tokens.scope,
    })
}

/// An RFC 6749 error body. Server failures are logged, not described.
fn oauth_error(error: &OAuthError) -> Response {
    let status = match error {
        OAuthError::InvalidClient => StatusCode::UNAUTHORIZED,
        OAuthError::TooManyClients => StatusCode::SERVICE_UNAVAILABLE,
        OAuthError::App(inner) => {
            tracing::error!(error = %inner, "oauth request failed");
            StatusCode::INTERNAL_SERVER_ERROR
        }
        _ => StatusCode::BAD_REQUEST,
    };
    let description = match error {
        OAuthError::App(_) => "internal error".to_string(),
        other => other.to_string(),
    };
    no_store(
        status,
        json!({ "error": error.code(), "error_description": description }),
    )
}

/// Token responses must not be cached (RFC 6749 section 5.1).
fn no_store(status: StatusCode, body: Value) -> Response {
    let mut response = (status, Json(body)).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}
