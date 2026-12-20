//! Which splits a flow report (cash flow, by category, by tag, by
//! counterparty) counts: the transaction list's filters, minus the dates
//! (the report's span), the kind (reports already split income from
//! expenses) and the scope (part of every report).

use saldo_core::{AccountId, BillId, BudgetId, CategoryId, TagId};
use sqlx::SqliteConnection;

use crate::amount_range::{self, AmountRange};
use crate::ctx::HouseholdCtx;
use crate::error::AppError;

/// Filters on the splits a flow report counts; the default counts all.
/// Unlike the transaction list, which shows a group if any of its splits
/// matches, a report counts each matching split on its own.
#[derive(Debug, Clone, Default)]
pub struct ReportFilter {
    /// Splits from or to this account.
    pub account_id: Option<AccountId>,
    pub category_id: Option<CategoryId>,
    /// Withdrawals and deposits without a category.
    pub no_category: bool,
    pub tag_id: Option<TagId>,
    pub budget_id: Option<BudgetId>,
    /// Withdrawals without a budget (a deposit without one is not
    /// unbudgeted spending).
    pub no_budget: bool,
    pub bill_id: Option<BillId>,
    /// Text searched in split descriptions and the group title.
    pub q: Option<String>,
    /// Only splits the bank confirmed (`true`) or not yet (`false`).
    pub reconciled: Option<bool>,
    /// Smallest split amount, a decimal string in `currency`.
    pub amount_min: Option<String>,
    /// Largest split amount, a decimal string in `currency`.
    pub amount_max: Option<String>,
    /// The currency of the amount range; the household's primary currency
    /// when empty. Only splits in this currency match a range.
    pub currency: Option<String>,
    /// Splits with (`true`) or without (`false`) an attachment.
    pub has_attachments: Option<bool>,
}

/// A [`ReportFilter`] in its stored form, bound into the report queries;
/// `None` (or `false`) means "any". The default matches every split.
#[derive(Debug, Default)]
pub(super) struct SplitConditions {
    pub(super) account_id: Option<String>,
    pub(super) category_id: Option<String>,
    pub(super) no_category: bool,
    pub(super) tag_id: Option<String>,
    pub(super) budget_id: Option<String>,
    pub(super) no_budget: bool,
    pub(super) bill_id: Option<String>,
    /// A `LIKE` pattern from `crate::search::contains_pattern`.
    pub(super) q: Option<String>,
    pub(super) reconciled: Option<bool>,
    pub(super) amounts: AmountRange,
    pub(super) has_attachments: Option<bool>,
}

impl SplitConditions {
    /// Checks `filter` and turns it into its stored form.
    pub(super) async fn resolve(
        conn: &mut SqliteConnection,
        ctx: &HouseholdCtx,
        filter: &ReportFilter,
    ) -> Result<Self, AppError> {
        let amounts = amount_range::parse(
            conn,
            ctx,
            filter.amount_min.as_deref(),
            filter.amount_max.as_deref(),
            filter.currency.as_deref(),
        )
        .await?;
        Ok(Self {
            account_id: filter.account_id.map(|id| id.to_string()),
            category_id: filter.category_id.map(|id| id.to_string()),
            no_category: filter.no_category,
            tag_id: filter.tag_id.map(|id| id.to_string()),
            budget_id: filter.budget_id.map(|id| id.to_string()),
            no_budget: filter.no_budget,
            bill_id: filter.bill_id.map(|id| id.to_string()),
            q: crate::search::contains_pattern(filter.q.as_deref()),
            reconciled: filter.reconciled,
            amounts,
            has_attachments: filter.has_attachments,
        })
    }
}
