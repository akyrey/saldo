//! `/attention`: what wants a decision (Phase 14), read-only.

use axum::Json;
use axum::extract::State;
use saldo_app::attention::AttentionView;
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::scope;
use crate::auth::Auth;
use crate::envelope::Data;
use crate::error::{ApiError, ErrorEnvelope};
use crate::extract::ApiQuery;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(get_attention))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AttentionQuery {
    /// `household` (default), `mine` or `user:<id>`; filters by account
    /// owner (bills are always listed).
    pub scope: Option<String>,
}

/// Uncategorised transactions of the last 90 days, overdue bills, statement
/// imports left in draft and accounts not reconciled for 45 days, plus the
/// bills still due this month (not counted in `total`).
#[utoipa::path(get, path = "/attention", tag = "attention", params(AttentionQuery),
    responses((status = 200, body = Data<AttentionView>), (status = 422, body = ErrorEnvelope)),
    security(("bearer" = []), ("cookie" = [])))]
pub async fn get_attention(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ApiQuery(query): ApiQuery<AttentionQuery>,
) -> Result<Json<Data<AttentionView>>, ApiError> {
    let scope = scope(query.scope.as_deref())?;
    let view = state.app.attention.summary(&auth.ctx, scope).await?;
    Ok(Json(Data::new(view)))
}
