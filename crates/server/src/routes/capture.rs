//! `/quick-capture`: a line typed on the phone, or a Shortcut's amount and
//! merchant, becomes a transaction (Phase 15). JSON for the app and for
//! Shortcuts; a multipart form when a receipt photo comes along.

use axum::Json;
use axum::extract::{DefaultBodyLimit, Multipart, State};
use axum::http::StatusCode;
use chrono::NaiveDate;
use saldo_app::attachments::MAX_SIZE;
use saldo_app::capture::{CaptureOverrides, CapturePhoto, CaptureProposal, CaptureRequest};
use saldo_app::ctx::Origin;
use saldo_app::error::AppError;
use saldo_app::transactions::TransactionGroupView;
use saldo_core::{AccountId, BudgetId, CategoryId, TagId};
use serde::Deserialize;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use crate::auth::Auth;
use crate::envelope::Data;
use crate::error::{ApiError, ErrorEnvelope};
use crate::extract::ApiJson;
use crate::state::AppState;

/// Room for the form fields around the largest accepted photo.
const BODY_LIMIT: usize = MAX_SIZE + 64 * 1024;

pub fn router() -> OpenApiRouter<AppState> {
    let photo = OpenApiRouter::new()
        .routes(routes!(capture_with_photo))
        .layer(DefaultBodyLimit::max(BODY_LIMIT));
    OpenApiRouter::new()
        .routes(routes!(preview_capture))
        .routes(routes!(capture))
        .merge(photo)
}

/// A line of `text` (`4.50 caffè satispay`), or an `amount` and a `payee`.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct QuickCaptureRequest {
    /// Amount, payee, optionally an account word and a date, in any order.
    pub text: Option<String>,
    /// Instead of `text`: the amount as text (`€4,50`, `+1200` for income).
    pub amount: Option<String>,
    /// With `amount`: who was paid (a Wallet merchant).
    pub payee: Option<String>,
    /// An account's name or part of it (a Wallet card name).
    pub account: Option<String>,
    pub account_id: Option<Uuid>,
    /// Overrides a date in the text; default today (household time).
    pub date: Option<NaiveDate>,
    /// Saving only: replaces the proposed category.
    pub category_id: Option<Uuid>,
    /// Saving only: replaces the proposed budget.
    pub budget_id: Option<Uuid>,
    /// Saving only: replaces the proposed tags; an empty list books none.
    pub tag_ids: Option<Vec<Uuid>>,
    /// Saving only: replaces the proposed description.
    pub description: Option<String>,
}

impl QuickCaptureRequest {
    fn request(&self) -> CaptureRequest {
        CaptureRequest {
            text: self.text.clone(),
            amount: self.amount.clone(),
            payee: self.payee.clone(),
            account: self.account.clone(),
            account_id: self.account_id.map(AccountId),
            date: self.date,
        }
    }

    fn overrides(&self) -> CaptureOverrides {
        CaptureOverrides {
            category_id: self.category_id.map(CategoryId),
            budget_id: self.budget_id.map(BudgetId),
            tag_ids: self
                .tag_ids
                .as_ref()
                .map(|ids| ids.iter().copied().map(TagId).collect()),
            description: self.description.clone(),
        }
    }
}

/// What saving would book (account, payee, category, budget, tags), without
/// saving.
#[utoipa::path(post, path = "/quick-capture/preview", tag = "quick-capture",
    request_body = QuickCaptureRequest,
    responses((status = 200, body = Data<CaptureProposal>), (status = 422, body = ErrorEnvelope)),
    security(("bearer" = []), ("cookie" = [])))]
pub async fn preview_capture(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ApiJson(body): ApiJson<QuickCaptureRequest>,
) -> Result<Json<Data<CaptureProposal>>, ApiError> {
    let proposal = state
        .app
        .capture
        .preview(&auth.ctx, &body.request())
        .await?;
    Ok(Json(Data::new(proposal)))
}

/// Books the line as a transaction; a new payee is created.
#[utoipa::path(post, path = "/quick-capture", tag = "quick-capture",
    request_body = QuickCaptureRequest,
    responses((status = 201, body = Data<TransactionGroupView>), (status = 422, body = ErrorEnvelope)),
    security(("bearer" = []), ("cookie" = [])))]
pub async fn capture(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ApiJson(body): ApiJson<QuickCaptureRequest>,
) -> Result<(StatusCode, Json<Data<TransactionGroupView>>), ApiError> {
    let view = state
        .app
        .capture
        .capture(
            &auth.ctx,
            Origin::Api,
            &body.request(),
            body.overrides(),
            None,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(Data::new(view))))
}

/// The multipart form (documentation only; the handler reads the parts).
#[derive(ToSchema)]
#[allow(dead_code)]
pub struct CaptureForm {
    text: Option<String>,
    amount: Option<String>,
    payee: Option<String>,
    account: Option<String>,
    account_id: Option<Uuid>,
    date: Option<NaiveDate>,
    category_id: Option<Uuid>,
    budget_id: Option<Uuid>,
    /// One part per tag; a single empty `tag_ids` part books no tags.
    tag_ids: Option<Vec<Uuid>>,
    description: Option<String>,
    /// The receipt (an image or PDF, at most 20 MiB).
    #[schema(value_type = String, format = Binary)]
    photo: Vec<u8>,
}

/// Like `POST /quick-capture`, as a multipart form with a `photo` attached
/// to the new transaction.
#[utoipa::path(post, path = "/quick-capture/with-photo", tag = "quick-capture",
    request_body(content = CaptureForm, content_type = "multipart/form-data"),
    responses((status = 201, body = Data<TransactionGroupView>), (status = 400, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope)),
    security(("bearer" = []), ("cookie" = [])))]
pub async fn capture_with_photo(
    State(state): State<AppState>,
    Auth(auth): Auth,
    multipart: Multipart,
) -> Result<(StatusCode, Json<Data<TransactionGroupView>>), ApiError> {
    let (body, photo) = read_form(multipart).await?;
    let view = state
        .app
        .capture
        .capture(
            &auth.ctx,
            Origin::Api,
            &body.request(),
            body.overrides(),
            Some(photo),
        )
        .await?;
    Ok((StatusCode::CREATED, Json(Data::new(view))))
}

async fn read_form(
    mut multipart: Multipart,
) -> Result<(QuickCaptureRequest, CapturePhoto), ApiError> {
    let bad = |e: axum::extract::multipart::MultipartError| ApiError::BadRequest(e.body_text());
    let mut body = QuickCaptureRequest::default();
    let mut photo = None;
    while let Some(field) = multipart.next_field().await.map_err(bad)? {
        let name = field.name().unwrap_or_default().to_string();
        if name == "photo" {
            photo = Some(CapturePhoto {
                filename: field.file_name().unwrap_or("receipt").to_string(),
                mime_type: field
                    .content_type()
                    .unwrap_or("application/octet-stream")
                    .to_string(),
                bytes: field.bytes().await.map_err(bad)?.to_vec(),
            });
            continue;
        }
        let value = field.text().await.map_err(bad)?;
        let value = Some(value).filter(|v| !v.trim().is_empty());
        set_field(&mut body, &name, value)?;
    }
    let photo = photo.ok_or_else(|| AppError::invalid("photo", "a photo part is required"))?;
    Ok((body, photo))
}

fn set_field(
    body: &mut QuickCaptureRequest,
    name: &str,
    value: Option<String>,
) -> Result<(), ApiError> {
    fn id(name: &str, value: Option<String>) -> Result<Option<Uuid>, AppError> {
        value
            .map(|v| {
                v.trim()
                    .parse()
                    .map_err(|_| AppError::invalid(name, "not an ID"))
            })
            .transpose()
    }
    match name {
        "text" => body.text = value,
        "amount" => body.amount = value,
        "payee" => body.payee = value,
        "account" => body.account = value,
        "description" => body.description = value,
        "account_id" => body.account_id = id(name, value)?,
        "category_id" => body.category_id = id(name, value)?,
        "budget_id" => body.budget_id = id(name, value)?,
        "tag_ids" => {
            let tags = body.tag_ids.get_or_insert_with(Vec::new);
            tags.extend(id(name, value)?);
        }
        "date" => {
            body.date = value
                .map(|v| {
                    v.trim()
                        .parse()
                        .map_err(|_| AppError::invalid("date", "use YYYY-MM-DD"))
                })
                .transpose()?
        }
        _ => {}
    }
    Ok(())
}
