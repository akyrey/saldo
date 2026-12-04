//! API routes under `/api/v1`. Each feature module returns its own router;
//! adding a feature means one new line here.

pub mod accounts;
pub mod attachments;
pub mod attention;
pub mod auth;
pub mod balances;
pub mod bills;
pub mod budgets;
pub mod capture;
pub mod categories;
pub mod credit_cards;
pub mod currencies;
pub mod enrichment;
pub mod event_stream;
pub mod events;
pub mod export;
pub mod goals;
pub mod health;
pub mod household;
pub mod notifications;
pub mod oauth;
pub mod oidc;
pub mod piggy_banks;
pub mod reconciliations;
pub mod recurrences;
pub mod report_trends;
pub mod reports;
pub mod rules;
pub mod saved_views;
pub mod setup;
pub mod sources;
pub mod statement_imports;
pub mod statement_profiles;
pub mod subscriptions;
pub mod tags;
pub mod templates;
pub mod transactions;
pub mod vouchers;
pub mod webhooks;

use saldo_app::error::AppError;
use saldo_app::page::PageRequest;
use saldo_app::scope::Scope;
use serde::{Deserialize, Deserializer};
use utoipa_axum::router::OpenApiRouter;

use crate::state::AppState;

pub fn api_router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .merge(setup::router())
        .merge(auth::router())
        .merge(oidc::router())
        .merge(household::router())
        .merge(currencies::router())
        .merge(balances::router())
        .merge(accounts::router())
        .merge(categories::router())
        .merge(tags::router())
        .merge(transactions::router())
        .merge(events::router())
        .merge(attachments::router())
        .merge(export::router())
        .merge(bills::router())
        .merge(rules::router())
        .merge(webhooks::router())
        .merge(event_stream::router())
        .merge(budgets::router())
        .merge(reports::router())
        .merge(report_trends::router())
        .merge(notifications::router())
        .merge(piggy_banks::router())
        .merge(recurrences::router())
        .merge(templates::router())
        .merge(subscriptions::router())
        .merge(reconciliations::router())
        .merge(saved_views::router())
        .merge(goals::router())
        .merge(credit_cards::router())
        .merge(statement_profiles::router())
        .merge(statement_imports::router())
        .merge(sources::router())
        .merge(enrichment::router())
        .merge(vouchers::router())
        .merge(attention::router())
        .merge(capture::router())
        .merge(oauth::router())
}

/// Checks `page` and `per_page` from a query string.
pub(crate) fn page(page: Option<u32>, per_page: Option<u32>) -> Result<PageRequest, AppError> {
    PageRequest::new(page, per_page)
}

/// Parses `scope`; missing means the whole household.
pub(crate) fn scope(text: Option<&str>) -> Result<Scope, AppError> {
    text.map_or(Ok(Scope::Household), Scope::parse)
}

/// For PATCH bodies: tells "field missing" (`None`) apart from "field set to
/// null" (`Some(None)`). Used with `#[serde(default, deserialize_with = ...)]`.
pub(crate) fn double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}
