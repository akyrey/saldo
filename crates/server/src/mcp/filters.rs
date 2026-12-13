//! The `filter` argument of the report tools (`cash_flow`,
//! `spending_breakdown`): the filters `search_transactions` takes, minus the
//! dates (the report's span) and the kind (income and expenses are apart).

use saldo_app::reports::ReportFilter;
use saldo_core::{AccountId, BudgetId, CategoryId, TagId};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::transactions::id_or_none;

/// A nested object rather than flat fields: serde cannot refuse unknown
/// fields (`deny_unknown_fields`) on a struct that flattens another one.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FilterArgs {
    q: Option<String>,
    account_id: Option<Uuid>,
    category_id: Option<String>,
    tag_id: Option<Uuid>,
    budget_id: Option<String>,
    amount_min: Option<String>,
    amount_max: Option<String>,
}

impl FilterArgs {
    /// The service's filter; `none` IDs become the "without one" flags.
    pub(super) fn into_filter(self) -> Result<ReportFilter, String> {
        let (category_id, no_category) = id_or_none("category_id", self.category_id.as_deref())?;
        let (budget_id, no_budget) = id_or_none("budget_id", self.budget_id.as_deref())?;
        Ok(ReportFilter {
            account_id: self.account_id.map(AccountId),
            category_id: category_id.map(CategoryId),
            no_category,
            tag_id: self.tag_id.map(TagId),
            budget_id: budget_id.map(BudgetId),
            no_budget,
            q: self.q,
            amount_min: self.amount_min,
            amount_max: self.amount_max,
            ..ReportFilter::default()
        })
    }
}

/// The JSON schema of the `filter` argument.
pub(super) fn filter_schema() -> Value {
    json!({
        "type": "object",
        "description": "Count only the splits that match every filter given, like \
                        search_transactions. Amounts are in the primary currency; a range \
                        leaves out splits in other currencies.",
        "additionalProperties": false,
        "properties": {
            "q": { "type": "string", "description": "Text in the description or title." },
            "account_id": { "type": "string", "format": "uuid", "description": "An account on either side." },
            "category_id": { "type": "string", "description": "A category ID, or `none` for uncategorised." },
            "tag_id": { "type": "string", "format": "uuid", "description": "A tag." },
            "budget_id": { "type": "string", "description": "A budget ID, or `none` for expenses without one." },
            "amount_min": { "type": "string", "description": "Smallest split amount, a decimal string such as \"12.50\"." },
            "amount_max": { "type": "string", "description": "Largest split amount, a decimal string." },
        },
    })
}
