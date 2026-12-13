//! The `search_transactions` tool: the transaction list's filters, with
//! account, category and tag names filled in so the assistant needs no
//! extra calls to read the answer.

use std::collections::HashMap;

use chrono::NaiveDate;
use saldo_app::ctx::HouseholdCtx;
use saldo_app::page::PageRequest;
use saldo_app::scope::Scope;
use saldo_app::transactions::{TransactionFilter, TransactionGroupView};
use saldo_core::{AccountId, BudgetId, CategoryId, TagId};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::calls::{ToolResult, all_categories, all_tags, app_error};
use crate::state::AppState;

/// Groups per page at most; smaller than the REST limit to keep answers short.
const MAX_SEARCH_PER_PAGE: u32 = 100;
const DEFAULT_SEARCH_PER_PAGE: u32 = 50;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchArgs {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    q: Option<String>,
    account_id: Option<Uuid>,
    category_id: Option<String>,
    tag_id: Option<Uuid>,
    budget_id: Option<String>,
    kind: Option<String>,
    amount_min: Option<String>,
    amount_max: Option<String>,
    page: Option<u32>,
    per_page: Option<u32>,
}

pub async fn search(state: &AppState, ctx: &HouseholdCtx, args: SearchArgs) -> ToolResult {
    let (category_id, no_category) = id_or_none("category_id", args.category_id.as_deref())?;
    let (budget_id, no_budget) = id_or_none("budget_id", args.budget_id.as_deref())?;
    let filter = TransactionFilter {
        from: args.from,
        to: args.to,
        account_id: args.account_id.map(AccountId),
        category_id: category_id.map(CategoryId),
        no_category,
        tag_id: args.tag_id.map(TagId),
        budget_id: budget_id.map(BudgetId),
        no_budget,
        kind: args.kind,
        q: args.q,
        amount_min: args.amount_min,
        amount_max: args.amount_max,
        scope: Scope::Household,
        ..TransactionFilter::default()
    };
    let per_page = args
        .per_page
        .unwrap_or(DEFAULT_SEARCH_PER_PAGE)
        .clamp(1, MAX_SEARCH_PER_PAGE);
    let request = PageRequest::new(args.page, Some(per_page)).map_err(app_error)?;
    let found = state.app.transactions.list(ctx, &filter, request).await;
    let found = found.map_err(app_error)?;
    let names = Names::load(state, ctx, &found.items).await?;
    let rows: Vec<Value> = found
        .items
        .iter()
        .flat_map(|group| group.splits.iter().map(move |split| (group, split)))
        .map(|(group, split)| {
            json!({
                "group_id": group.id,
                "title": group.title,
                "date": split.date,
                "kind": split.kind,
                "description": split.description,
                "amount": split.amount,
                "currency": split.currency,
                "foreign_amount": split.foreign_amount,
                "foreign_currency": split.foreign_currency,
                "source": names.account(&split.source_account_id),
                "destination": names.account(&split.destination_account_id),
                "category": split.category_id.as_deref().map(|id| names.category(id)),
                "tags": split.tag_ids.iter().map(|id| names.tag(id)).collect::<Vec<_>>(),
                "budget_id": split.budget_id,
                "bill_id": split.bill_id,
                "reconciled": split.reconciled,
                "notes": split.notes,
            })
        })
        .collect();
    Ok(json!({
        "page": found.page,
        "per_page": found.per_page,
        "has_more": found.has_more,
        "splits": rows,
    }))
}

/// A filter that is an ID or `none`, as `GET /transactions` reads it.
pub(super) fn id_or_none(field: &str, text: Option<&str>) -> Result<(Option<Uuid>, bool), String> {
    match text.map(str::trim) {
        None | Some("") => Ok((None, false)),
        Some("none") => Ok((None, true)),
        Some(id) => id
            .parse()
            .map(|id| (Some(id), false))
            .map_err(|_| format!("{field} must be an ID or none")),
    }
}

/// Names by ID for the accounts, categories and tags on one page.
struct Names {
    accounts: HashMap<String, String>,
    categories: HashMap<String, String>,
    tags: HashMap<String, String>,
}

impl Names {
    async fn load(
        state: &AppState,
        ctx: &HouseholdCtx,
        groups: &[TransactionGroupView],
    ) -> Result<Self, String> {
        let mut names = Names {
            accounts: HashMap::new(),
            categories: HashMap::new(),
            tags: HashMap::new(),
        };
        for split in groups.iter().flat_map(|g| &g.splits) {
            for id in [&split.source_account_id, &split.destination_account_id] {
                if names.accounts.contains_key(id) {
                    continue;
                }
                let parsed = id.parse().map_err(|_| "corrupt account ID".to_string())?;
                let account = state.app.accounts.get(ctx, AccountId(parsed)).await;
                names
                    .accounts
                    .insert(id.clone(), account.map_err(app_error)?.name);
            }
        }
        let wants_categories = groups
            .iter()
            .flat_map(|g| &g.splits)
            .any(|s| s.category_id.is_some());
        if wants_categories {
            let categories = all_categories(state, ctx).await?;
            names.categories = categories.into_iter().map(|c| (c.id, c.name)).collect();
        }
        let wants_tags = groups
            .iter()
            .flat_map(|g| &g.splits)
            .any(|s| !s.tag_ids.is_empty());
        if wants_tags {
            let tags = all_tags(state, ctx).await?;
            names.tags = tags.into_iter().map(|t| (t.id, t.name)).collect();
        }
        Ok(names)
    }

    fn account(&self, id: &str) -> Value {
        json!({ "id": id, "name": self.accounts.get(id) })
    }

    fn category(&self, id: &str) -> Value {
        json!({ "id": id, "name": self.categories.get(id) })
    }

    fn tag(&self, id: &str) -> Value {
        json!({ "id": id, "name": self.tags.get(id) })
    }
}
