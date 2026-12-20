//! `/reports/*`: net worth, cash flow, by category, by tag, budget vs actual,
//! and the cash-flow forecast.

use axum::Json;
use axum::extract::State;
use chrono::NaiveDate;
use saldo_app::reports::{
    BreakdownReport, BudgetReport, CashFlowReport, ForecastQuery, ForecastReport, Interval,
    NetWorthReport, ReportFilter, ReportQuery,
};
use saldo_core::{AccountId, BillId, BudgetId, CategoryId, TagId};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::scope;
use super::transactions::id_or_none;
use crate::auth::Auth;
use crate::envelope::Data;
use crate::error::{ApiError, ErrorEnvelope};
use crate::extract::ApiQuery;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(net_worth))
        .routes(routes!(cash_flow))
        .routes(routes!(by_category))
        .routes(routes!(by_tag))
        .routes(routes!(budget_vs_actual))
        .routes(routes!(forecast))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReportParams {
    /// First date, `YYYY-MM-DD`.
    pub from: NaiveDate,
    /// Last date (inclusive), `YYYY-MM-DD`.
    pub to: NaiveDate,
    /// `day`, `week` (from Monday), `month` (default) or `year`; at most 1000 intervals.
    pub interval: Option<String>,
    /// `household` (default), `mine` or `user:<id>`: filters by account owner.
    pub scope: Option<String>,
}

impl ReportParams {
    pub(crate) fn query(&self) -> Result<ReportQuery, ApiError> {
        report_query(
            self.from,
            self.to,
            self.interval.as_deref(),
            self.scope.as_deref(),
        )
    }
}

fn report_query(
    from: NaiveDate,
    to: NaiveDate,
    interval: Option<&str>,
    scope_text: Option<&str>,
) -> Result<ReportQuery, ApiError> {
    Ok(ReportQuery {
        from,
        to,
        interval: interval.map_or(Ok(Interval::default()), Interval::parse)?,
        scope: scope(scope_text)?,
    })
}

/// The parameters of the reports that sum splits (cash flow and the
/// breakdowns): [`ReportParams`] plus the transaction list's filters, without
/// `kind`. Each matching split counts on its own.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FlowReportParams {
    /// First date, `YYYY-MM-DD`.
    pub from: NaiveDate,
    /// Last date (inclusive), `YYYY-MM-DD`.
    pub to: NaiveDate,
    /// `day`, `week` (from Monday), `month` (default) or `year`; at most 1000 intervals.
    pub interval: Option<String>,
    /// `household` (default), `mine` or `user:<id>`: filters by account owner.
    pub scope: Option<String>,
    /// Only splits from or to this account.
    pub account_id: Option<Uuid>,
    /// A category ID, or `none` for withdrawals and deposits without one.
    pub category_id: Option<String>,
    pub tag_id: Option<Uuid>,
    /// A budget ID, or `none` for withdrawals without one.
    pub budget_id: Option<String>,
    pub bill_id: Option<Uuid>,
    /// Text in a split description or the group title.
    pub q: Option<String>,
    /// Only splits the bank confirmed (`true`) or not yet (`false`).
    pub reconciled: Option<bool>,
    /// Smallest split amount, a decimal string such as `"12.50"`.
    pub amount_min: Option<String>,
    /// Largest split amount, a decimal string.
    pub amount_max: Option<String>,
    /// The currency of `amount_min`/`amount_max` (default: the household's
    /// primary currency). Only splits in it match an amount range.
    pub currency: Option<String>,
    /// Splits with (`true`) or without (`false`) an attachment.
    pub has_attachments: Option<bool>,
}

impl FlowReportParams {
    pub(crate) fn query(&self) -> Result<ReportQuery, ApiError> {
        report_query(
            self.from,
            self.to,
            self.interval.as_deref(),
            self.scope.as_deref(),
        )
    }

    pub(crate) fn filter(&self) -> Result<ReportFilter, ApiError> {
        let (category_id, no_category) = id_or_none("category_id", self.category_id.as_deref())?;
        let (budget_id, no_budget) = id_or_none("budget_id", self.budget_id.as_deref())?;
        Ok(ReportFilter {
            account_id: self.account_id.map(AccountId),
            category_id: category_id.map(CategoryId),
            no_category,
            tag_id: self.tag_id.map(TagId),
            budget_id: budget_id.map(BudgetId),
            no_budget,
            bill_id: self.bill_id.map(BillId),
            q: self.q.clone(),
            reconciled: self.reconciled,
            amount_min: self.amount_min.clone(),
            amount_max: self.amount_max.clone(),
            currency: self.currency.clone(),
            has_attachments: self.has_attachments,
        })
    }
}

/// Asset and liability balances counted in net worth, at the end of each
/// interval, per account currency.
#[utoipa::path(get, path = "/reports/net-worth", tag = "reports", params(ReportParams),
    responses((status = 200, body = Data<NetWorthReport>), (status = 422, body = ErrorEnvelope)), security(("bearer" = []), ("cookie" = [])))]
pub async fn net_worth(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ApiQuery(params): ApiQuery<ReportParams>,
) -> Result<Json<Data<NetWorthReport>>, ApiError> {
    let report = state
        .app
        .reports
        .net_worth(&auth.ctx, &params.query()?)
        .await?;
    Ok(Json(Data::new(report)))
}

/// Income (deposits) and expenses (withdrawals) per interval and currency;
/// transfers between own accounts are neither.
#[utoipa::path(get, path = "/reports/cash-flow", tag = "reports", params(FlowReportParams),
    responses((status = 200, body = Data<CashFlowReport>), (status = 422, body = ErrorEnvelope)), security(("bearer" = []), ("cookie" = [])))]
pub async fn cash_flow(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ApiQuery(params): ApiQuery<FlowReportParams>,
) -> Result<Json<Data<CashFlowReport>>, ApiError> {
    let report = state
        .app
        .reports
        .cash_flow(&auth.ctx, &params.query()?, &params.filter()?)
        .await?;
    Ok(Json(Data::new(report)))
}

/// Income and expenses per category.
#[utoipa::path(get, path = "/reports/by-category", tag = "reports", params(FlowReportParams),
    responses((status = 200, body = Data<BreakdownReport>), (status = 422, body = ErrorEnvelope)), security(("bearer" = []), ("cookie" = [])))]
pub async fn by_category(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ApiQuery(params): ApiQuery<FlowReportParams>,
) -> Result<Json<Data<BreakdownReport>>, ApiError> {
    let report = state
        .app
        .reports
        .by_category(&auth.ctx, &params.query()?, &params.filter()?)
        .await?;
    Ok(Json(Data::new(report)))
}

/// Income and expenses per tag; a split counts once for each of its tags.
#[utoipa::path(get, path = "/reports/by-tag", tag = "reports", params(FlowReportParams),
    responses((status = 200, body = Data<BreakdownReport>), (status = 422, body = ErrorEnvelope)), security(("bearer" = []), ("cookie" = [])))]
pub async fn by_tag(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ApiQuery(params): ApiQuery<FlowReportParams>,
) -> Result<Json<Data<BreakdownReport>>, ApiError> {
    let report = state
        .app
        .reports
        .by_tag(&auth.ctx, &params.query()?, &params.filter()?)
        .await?;
    Ok(Json(Data::new(report)))
}

/// Per budget: limits starting in each interval and what was spent on it
/// (withdrawals minus deposits booked on it).
#[utoipa::path(get, path = "/reports/budget-vs-actual", tag = "reports", params(ReportParams),
    responses((status = 200, body = Data<BudgetReport>), (status = 422, body = ErrorEnvelope)), security(("bearer" = []), ("cookie" = [])))]
pub async fn budget_vs_actual(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ApiQuery(params): ApiQuery<ReportParams>,
) -> Result<Json<Data<BudgetReport>>, ApiError> {
    let report = state
        .app
        .reports
        .budget_vs_actual(&auth.ctx, &params.query()?)
        .await?;
    Ok(Json(Data::new(report)))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ForecastParams {
    /// Last date (inclusive), `YYYY-MM-DD`: after today, at most 24 months ahead.
    pub to: NaiveDate,
    /// `day`, `week` (default) or `month`.
    pub interval: Option<String>,
    /// `household` (default), `mine` or `user:<id>`: filters by account owner.
    pub scope: Option<String>,
    /// One asset or liability account instead of all those counted in net worth.
    pub account_id: Option<Uuid>,
}

/// The balance projected from today to `to`: transactions already entered
/// with a later date, recurrences that will fire, and bills at their highest
/// amount (paid from the account that paid them last; a bill a recurrence
/// pays counts once). Per account currency, with the lowest point.
#[utoipa::path(get, path = "/reports/forecast", tag = "reports", params(ForecastParams),
    responses((status = 200, body = Data<ForecastReport>), (status = 422, body = ErrorEnvelope)), security(("bearer" = []), ("cookie" = [])))]
pub async fn forecast(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ApiQuery(params): ApiQuery<ForecastParams>,
) -> Result<Json<Data<ForecastReport>>, ApiError> {
    let query = ForecastQuery {
        to: params.to,
        interval: params
            .interval
            .as_deref()
            .map_or(Ok(Interval::Week), Interval::parse)?,
        scope: scope(params.scope.as_deref())?,
        account_id: params.account_id.map(AccountId),
    };
    let today = state.app.identity.household_today(&auth.ctx).await?;
    let report = state.app.reports.forecast(&auth.ctx, today, &query).await?;
    Ok(Json(Data::new(report)))
}
