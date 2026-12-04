//! `/oauth/authorize` and `/oauth/grants`: what the web app's consent
//! screen and "Connected apps" card use (Phase 15). The OAuth endpoints
//! clients call themselves are in `mcp/oauth.rs`.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use saldo_app::error::AppError;
use saldo_app::identity::oauth::{AuthorizeRequest, GrantView, OAuthError};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::auth::Auth;
use crate::envelope::Data;
use crate::error::{ApiError, ErrorEnvelope};
use crate::extract::{ApiJson, ApiPath, ApiQuery};
use crate::mcp::oauth::resource_ok;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(describe_authorization, decide_authorization))
        .routes(routes!(list_grants))
        .routes(routes!(revoke_grant))
}

/// The authorization request, as the client put it in the URL.
#[derive(Debug, Clone, Deserialize, IntoParams, ToSchema)]
#[into_params(parameter_in = Query)]
pub struct AuthorizeParams {
    pub response_type: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub code_challenge: String,
    pub code_challenge_method: String,
    pub scope: Option<String>,
    /// Handed back to the client unchanged.
    pub state: Option<String>,
    pub resource: Option<String>,
}

impl AuthorizeParams {
    fn request(&self, state: &AppState) -> Result<AuthorizeRequest, ApiError> {
        if !resource_ok(state, self.resource.as_deref()) {
            return Err(AppError::invalid("resource", "is not this server's MCP endpoint").into());
        }
        Ok(AuthorizeRequest {
            response_type: self.response_type.clone(),
            client_id: self.client_id.clone(),
            redirect_uri: self.redirect_uri.clone(),
            code_challenge: self.code_challenge.clone(),
            code_challenge_method: self.code_challenge_method.clone(),
            scope: self.scope.clone(),
        })
    }
}

/// What the consent screen shows.
#[derive(Debug, Serialize, ToSchema)]
pub struct AuthorizationView {
    pub client_name: String,
    /// The host the browser returns to (`claude.ai`).
    pub redirect_host: String,
    pub scope: String,
}

/// Checks an authorization request for the consent screen. Errors are
/// shown there, never sent to the client's redirect URI.
#[utoipa::path(get, path = "/oauth/authorize", tag = "oauth", params(AuthorizeParams),
    responses((status = 200, body = Data<AuthorizationView>), (status = 422, body = ErrorEnvelope)),
    security(("cookie" = [])))]
pub async fn describe_authorization(
    State(state): State<AppState>,
    Auth(_): Auth,
    ApiQuery(params): ApiQuery<AuthorizeParams>,
) -> Result<Json<Data<AuthorizationView>>, ApiError> {
    let request = params.request(&state)?;
    let client = state
        .app
        .identity
        .check_authorization(&request)
        .await
        .map_err(shown)?;
    let redirect_host = url::Url::parse(&request.redirect_uri)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_default();
    Ok(Json(Data::new(AuthorizationView {
        client_name: client.name,
        redirect_host,
        scope: request.scope.unwrap_or_else(|| "mcp".into()),
    })))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AuthorizationDecision {
    #[serde(flatten)]
    pub params: AuthorizeParams,
    /// `true` to allow, `false` to refuse.
    pub approve: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuthorizationRedirect {
    /// Where the browser goes next: the client's redirect URI with `code`
    /// (or `error=access_denied`), `state` and `iss`.
    pub redirect_to: String,
}

/// The member's answer. Cookie only (with the CSRF check), so another site
/// cannot approve on their behalf.
#[utoipa::path(post, path = "/oauth/authorize", tag = "oauth", request_body = AuthorizationDecision,
    responses((status = 200, body = Data<AuthorizationRedirect>), (status = 422, body = ErrorEnvelope)),
    security(("cookie" = [])))]
pub async fn decide_authorization(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ApiJson(decision): ApiJson<AuthorizationDecision>,
) -> Result<Json<Data<AuthorizationRedirect>>, ApiError> {
    if auth.is_token {
        // A script with a token must not approve on the member's behalf.
        return Err(AppError::Forbidden.into());
    }
    let params = decision.params;
    let request = params.request(&state)?;
    let identity = &state.app.identity;
    let answer = if decision.approve {
        let code = identity
            .approve_authorization(&auth.ctx, &request)
            .await
            .map_err(shown)?;
        ("code", code)
    } else {
        identity
            .check_authorization(&request)
            .await
            .map_err(shown)?;
        ("error", "access_denied".to_string())
    };
    let mut url = url::Url::parse(&request.redirect_uri)
        .map_err(|_| AppError::invalid("redirect_uri", "not a URL"))?;
    {
        let mut query = url.query_pairs_mut();
        query.append_pair(answer.0, &answer.1);
        if let Some(client_state) = &params.state {
            query.append_pair("state", client_state);
        }
        query.append_pair("iss", &state.config.public_url);
    }
    Ok(Json(Data::new(AuthorizationRedirect {
        redirect_to: url.to_string(),
    })))
}

/// The caller's connected apps (OAuth clients they approved).
#[utoipa::path(get, path = "/oauth/grants", tag = "oauth",
    responses((status = 200, body = Data<Vec<GrantView>>)),
    security(("bearer" = []), ("cookie" = [])))]
pub async fn list_grants(
    State(state): State<AppState>,
    Auth(auth): Auth,
) -> Result<Json<Data<Vec<GrantView>>>, ApiError> {
    Ok(Json(Data::new(
        state.app.identity.list_grants(&auth.ctx).await?,
    )))
}

/// Disconnects an app: its tokens stop working at once.
#[utoipa::path(delete, path = "/oauth/grants/{id}", tag = "oauth", params(("id" = String, Path)),
    responses((status = 204), (status = 404, body = ErrorEnvelope)),
    security(("bearer" = []), ("cookie" = [])))]
pub async fn revoke_grant(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ApiPath(id): ApiPath<String>,
) -> Result<StatusCode, ApiError> {
    state.app.identity.revoke_grant(&auth.ctx, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// An OAuth error as a 422 the consent screen can show.
fn shown(error: OAuthError) -> ApiError {
    match error {
        OAuthError::App(inner) => inner.into(),
        other => AppError::invalid(other.code(), other.to_string()).into(),
    }
}
