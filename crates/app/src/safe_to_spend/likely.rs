//! "Likely payments": withdrawals that repeated in past months and are due
//! again by the month end, from the subscription suggestions. A guess, so
//! counterparties something planned already covers are left out to avoid
//! counting a payment twice.

use std::collections::HashSet;

use saldo_core::Currency;
use saldo_core::bills::BillFrequency;
use saldo_core::due_dates_until;
use sqlx::SqlitePool;

use super::parts::minor;
use super::{Item, Month};
use crate::ctx::HouseholdCtx;
use crate::error::{AppError, parse_stored};
use crate::scope::Scope;
use crate::subscriptions::SubscriptionService;

/// One item per expected due date of each suggestion in the primary
/// currency, at its highest amount, sorted by date then name. Suggestions
/// already linked to a bill never appear (the detector leaves them out).
pub(super) async fn payments(
    pool: &SqlitePool,
    subscriptions: &SubscriptionService,
    ctx: &HouseholdCtx,
    scope: Scope,
    month: Month,
    currency: &Currency,
) -> Result<Vec<Item>, AppError> {
    let code = currency.code().to_string();
    let planned = planned_counterparties(pool, ctx, month).await?;
    let mut items = Vec::new();
    for candidate in subscriptions.candidates(ctx, scope).await? {
        if candidate.currency != code || planned.contains(&candidate.account_id) {
            continue;
        }
        let frequency = BillFrequency::parse(&candidate.frequency).ok_or_else(|| {
            AppError::Internal(format!("bad frequency {:?}", candidate.frequency))
        })?;
        let amount = minor(&candidate.amount_max, currency)?;
        let next_due = parse_stored(&candidate.next_due)?;
        for due in due_dates_until(frequency, next_due, month.end) {
            items.push(Item {
                part: "likely",
                source: "subscription".to_string(),
                source_id: candidate.account_id.clone(),
                title: candidate.account_name.clone(),
                date: Some(due.to_string()),
                amount,
            });
        }
    }
    items.sort_by(|a, b| (&a.date, &a.title).cmp(&(&b.date, &b.title)));
    Ok(items)
}

/// Expense accounts that an active recurrence pays, or that a withdrawal
/// dated after today (up to the month end) pays: the forecast counts those.
async fn planned_counterparties(
    pool: &SqlitePool,
    ctx: &HouseholdCtx,
    month: Month,
) -> Result<HashSet<String>, AppError> {
    let household_id = ctx.household_id.to_string();
    let (today, end) = (month.today.to_string(), month.end.to_string());
    let ids = sqlx::query_scalar!(
        r#"SELECT s.destination_account_id AS "id!" FROM splits s
           WHERE s.household_id = ?1 AND s.kind = 'withdrawal' AND s.date > ?2 AND s.date <= ?3
           UNION
           SELECT rs.destination_account_id AS "id!" FROM recurrence_splits rs
           JOIN recurrences r ON r.id = rs.recurrence_id AND r.household_id = rs.household_id
           WHERE rs.household_id = ?1 AND r.active = 1"#,
        household_id,
        today,
        end,
    )
    .fetch_all(pool)
    .await?;
    Ok(ids.into_iter().collect())
}
