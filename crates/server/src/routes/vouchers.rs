//! `/accounts/{id}/meal-vouchers`: a voucher account's plan, used to split
//! new withdrawals into vouchers and the rest (owner's request, 2026-12-01).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use saldo_app::ctx::Origin;
use saldo_app::vouchers::{PlanInput, VoucherPlanView};
use saldo_core::AccountId;
use serde::Deserialize;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use crate::auth::Auth;
use crate::envelope::Data;
use crate::error::{ApiError, ErrorEnvelope};
use crate::extract::{ApiJson, ApiPath};
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(
        get_voucher_plan,
        put_voucher_plan,
        delete_voucher_plan
    ))
}

/// The meal voucher plan of an account.
#[utoipa::path(get, path = "/accounts/{id}/meal-vouchers", tag = "meal-vouchers",
    params(("id" = Uuid, Path)),
    responses((status = 200, body = Data<VoucherPlanView>), (status = 404, body = ErrorEnvelope)),
    security(("bearer" = []), ("cookie" = [])))]
pub async fn get_voucher_plan(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<Data<VoucherPlanView>>, ApiError> {
    let view = state
        .app
        .vouchers
        .get_plan(&auth.ctx, AccountId(id))
        .await?;
    Ok(Json(Data::new(view)))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VoucherPlanRequest {
    /// Voucher values as decimal strings in the rest account's currency,
    /// e.g. `["8.00", "10.00"]`; at least one, at most ten.
    pub face_values: Vec<String>,
    /// An active asset account, not the voucher account: it pays what the
    /// vouchers do not cover.
    pub remainder_account_id: Uuid,
    /// The most vouchers one payment may use; omit or null for no cap.
    pub max_per_payment: Option<i64>,
}

/// Creates (201) or replaces (200) the meal voucher plan of an asset
/// account. From then on, a new withdrawal from it is split: the vouchers
/// pay as much as they can (within the cap and the vouchers left on the
/// account), the rest account pays the rest.
#[utoipa::path(put, path = "/accounts/{id}/meal-vouchers", tag = "meal-vouchers",
    params(("id" = Uuid, Path)), request_body = VoucherPlanRequest,
    responses((status = 200, body = Data<VoucherPlanView>), (status = 201, body = Data<VoucherPlanView>),
        (status = 404, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope)),
    security(("bearer" = []), ("cookie" = [])))]
pub async fn put_voucher_plan(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<VoucherPlanRequest>,
) -> Result<(StatusCode, Json<Data<VoucherPlanView>>), ApiError> {
    let input = PlanInput {
        face_values: body.face_values,
        remainder_account_id: AccountId(body.remainder_account_id),
        max_per_payment: body.max_per_payment,
    };
    let (view, created) = state
        .app
        .vouchers
        .put_plan(&auth.ctx, Origin::Api, AccountId(id), input)
        .await?;
    let status = if created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((status, Json(Data::new(view))))
}

/// Removes the plan; transactions already split stay as they are.
#[utoipa::path(delete, path = "/accounts/{id}/meal-vouchers", tag = "meal-vouchers",
    params(("id" = Uuid, Path)),
    responses((status = 204), (status = 404, body = ErrorEnvelope)),
    security(("bearer" = []), ("cookie" = [])))]
pub async fn delete_voucher_plan(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .app
        .vouchers
        .delete_plan(&auth.ctx, Origin::Api, AccountId(id))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
