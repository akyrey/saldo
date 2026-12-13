//! What each MCP tool does: parse its arguments, call the services the REST
//! API uses, and return a JSON object. Errors are plain messages for the
//! assistant to read.

use chrono::NaiveDate;
use saldo_app::accounts::AccountFilter;
use saldo_app::budgets::BudgetFilter;
use saldo_app::categories::CategoryView;
use saldo_app::ctx::HouseholdCtx;
use saldo_app::error::AppError;
use saldo_app::page::{MAX_PER_PAGE, PageRequest};
use saldo_app::reports::{Interval, Metric, ReportQuery, YearOverYearQuery};
use saldo_app::scope::Scope;
use saldo_app::tags::TagView;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::filters::FilterArgs;
use crate::state::AppState;

/// A tool's answer, or the message to show when it failed.
pub(super) type ToolResult = Result<Value, String>;

/// Tags returned at most by `list_tags`.
const MAX_TAGS: usize = 200;
/// Items per currency `spending_breakdown` returns by default.
const DEFAULT_BREAKDOWN_LIMIT: usize = 30;

pub async fn run(state: &AppState, ctx: &HouseholdCtx, name: &str, args: Value) -> ToolResult {
    // Some clients send `null` for a tool without arguments.
    let args = if args.is_null() { json!({}) } else { args };
    match name {
        "household_info" => household_info(state, ctx).await,
        "needs_attention" => {
            let view = state.app.attention.summary(ctx, Scope::Household).await;
            to_json(view.map_err(app_error)?)
        }
        "list_accounts" => list_accounts(state, ctx, parse(args)?).await,
        "list_categories" => list_categories(state, ctx).await,
        "list_tags" => list_tags(state, ctx, parse(args)?).await,
        "list_budgets" => {
            let filter = BudgetFilter { active: Some(true) };
            let page = state
                .app
                .budgets
                .list(ctx, &filter, PageRequest::max())
                .await;
            Ok(json!({ "budgets": to_json(page.map_err(app_error)?.items)? }))
        }
        "list_bills" => {
            let page = state.app.bills.list(ctx, PageRequest::max()).await;
            Ok(json!({ "bills": to_json(page.map_err(app_error)?.items)? }))
        }
        "search_transactions" => super::transactions::search(state, ctx, parse(args)?).await,
        "spending_breakdown" => spending_breakdown(state, ctx, parse(args)?).await,
        "cash_flow" => cash_flow(state, ctx, parse(args)?).await,
        "net_worth" => {
            let query = report_query(parse(args)?)?;
            to_json(
                state
                    .app
                    .reports
                    .net_worth(ctx, &query)
                    .await
                    .map_err(app_error)?,
            )
        }
        "budget_vs_actual" => {
            let query = report_query(parse(args)?)?;
            let report = state.app.reports.budget_vs_actual(ctx, &query).await;
            to_json(report.map_err(app_error)?)
        }
        "year_over_year" => year_over_year(state, ctx, parse(args)?).await,
        "safe_to_spend" => {
            let view = state.app.safe_to_spend.current(ctx, Scope::Household).await;
            to_json(view.map_err(app_error)?)
        }
        other => match super::writes::run(state, ctx, other, args).await {
            Some(result) => result,
            None => Err(format!("unknown tool {other:?}")),
        },
    }
}

/// Reads a tool's arguments into its struct (unknown fields are refused,
/// so a misspelt filter is reported instead of silently ignored).
pub(super) fn parse<T: DeserializeOwned>(args: Value) -> Result<T, String> {
    serde_json::from_value(args).map_err(|e| format!("bad arguments: {e}"))
}

pub(super) fn to_json<T: serde::Serialize>(value: T) -> ToolResult {
    serde_json::to_value(value).map_err(|e| format!("could not encode the answer: {e}"))
}

/// The assistant sees validation messages as they are; database and
/// internal failures are logged here and reported only as "internal error".
pub(super) fn app_error(error: AppError) -> String {
    match error {
        AppError::Database(_) | AppError::Internal(_) => {
            tracing::error!(%error, "MCP tool failed");
            "internal error".to_string()
        }
        AppError::NotFound => "not found".to_string(),
        other => other.to_string(),
    }
}

async fn household_info(state: &AppState, ctx: &HouseholdCtx) -> ToolResult {
    let household = state.app.identity.get_household(ctx).await;
    let household = household.map_err(app_error)?;
    let today = state.app.identity.household_today(ctx).await;
    Ok(json!({
        "today": today.map_err(app_error)?.to_string(),
        "household": household.name,
        "primary_currency": household.primary_currency,
        "timezone": household.timezone,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AccountArgs {
    #[serde(rename = "type")]
    account_type: Option<String>,
    q: Option<String>,
    #[serde(default)]
    include_inactive: bool,
}

/// Accounts with balances. IBAN, BIC and account number are left out on
/// purpose: an assistant never needs them to answer a question.
async fn list_accounts(state: &AppState, ctx: &HouseholdCtx, args: AccountArgs) -> ToolResult {
    let types: Vec<Option<String>> = match (args.account_type, &args.q) {
        (Some(kind), _) => vec![Some(kind)],
        (None, Some(_)) => vec![None],
        (None, None) => vec![Some("asset".into()), Some("liability".into())],
    };
    let mut rows = Vec::new();
    let mut truncated = false;
    for account_type in types {
        let filter = AccountFilter {
            account_type,
            active: (!args.include_inactive).then_some(true),
            scope: Scope::Household,
            q: args.q.clone(),
        };
        let accounts = state
            .app
            .accounts
            .list(ctx, &filter, PageRequest::max())
            .await;
        let accounts = accounts.map_err(app_error)?;
        let balances = state
            .app
            .accounts
            .balances(ctx, &filter, None, PageRequest::max())
            .await;
        let balances = balances.map_err(app_error)?;
        truncated |= accounts.total > i64::from(MAX_PER_PAGE);
        // Both lists come in the same order for the same filter and page.
        for (account, balance) in accounts.items.into_iter().zip(balances.items) {
            rows.push(json!({
                "id": account.id,
                "name": account.name,
                "type": account.account_type,
                "currency": account.currency,
                "balance": balance.balance,
                "active": account.active,
                "asset_role": account.asset_role,
                "liability_type": account.liability_type,
                "include_net_worth": account.include_net_worth,
            }));
        }
    }
    Ok(json!({ "accounts": rows, "truncated": truncated }))
}

async fn list_categories(state: &AppState, ctx: &HouseholdCtx) -> ToolResult {
    let categories = all_categories(state, ctx).await?;
    let rows: Vec<Value> = categories
        .into_iter()
        .map(|c| json!({ "id": c.id, "name": c.name }))
        .collect();
    Ok(json!({ "categories": rows }))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TagArgs {
    q: Option<String>,
}

async fn list_tags(state: &AppState, ctx: &HouseholdCtx, args: TagArgs) -> ToolResult {
    let wanted = args.q.unwrap_or_default().to_lowercase();
    let matching: Vec<Value> = all_tags(state, ctx)
        .await?
        .into_iter()
        .filter(|tag| tag.name.to_lowercase().contains(&wanted))
        .map(|tag| json!({ "id": tag.id, "name": tag.name }))
        .collect();
    let truncated = matching.len() > MAX_TAGS;
    let tags: Vec<Value> = matching.into_iter().take(MAX_TAGS).collect();
    Ok(json!({ "tags": tags, "truncated": truncated }))
}

/// Every category, by name (the list endpoint pages; this reads them all).
pub(super) async fn all_categories(
    state: &AppState,
    ctx: &HouseholdCtx,
) -> Result<Vec<CategoryView>, String> {
    let mut all = Vec::new();
    for page in 1.. {
        let request = PageRequest::new(Some(page), Some(MAX_PER_PAGE)).map_err(app_error)?;
        let found = state
            .app
            .categories
            .list(ctx, request)
            .await
            .map_err(app_error)?;
        let done = found.items.len() < MAX_PER_PAGE as usize;
        all.extend(found.items);
        if done {
            break;
        }
    }
    Ok(all)
}

/// Every tag, by name.
pub(super) async fn all_tags(state: &AppState, ctx: &HouseholdCtx) -> Result<Vec<TagView>, String> {
    let mut all = Vec::new();
    for page in 1.. {
        let request = PageRequest::new(Some(page), Some(MAX_PER_PAGE)).map_err(app_error)?;
        let found = state.app.tags.list(ctx, request).await.map_err(app_error)?;
        let done = found.items.len() < MAX_PER_PAGE as usize;
        all.extend(found.items);
        if done {
            break;
        }
    }
    Ok(all)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReportArgs {
    from: NaiveDate,
    to: NaiveDate,
    interval: Option<String>,
}

fn report_query(args: ReportArgs) -> Result<ReportQuery, String> {
    let interval = match args.interval.as_deref() {
        Some(text) => Interval::parse(text).map_err(app_error)?,
        None => Interval::Month,
    };
    Ok(ReportQuery {
        from: args.from,
        to: args.to,
        interval,
        scope: Scope::Household,
    })
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CashFlowArgs {
    from: NaiveDate,
    to: NaiveDate,
    interval: Option<String>,
    #[serde(default)]
    filter: FilterArgs,
}

async fn cash_flow(state: &AppState, ctx: &HouseholdCtx, args: CashFlowArgs) -> ToolResult {
    let filter = args.filter.into_filter()?;
    let query = report_query(ReportArgs {
        from: args.from,
        to: args.to,
        interval: args.interval,
    })?;
    let report = state.app.reports.cash_flow(ctx, &query, &filter).await;
    to_json(report.map_err(app_error)?)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BreakdownArgs {
    from: NaiveDate,
    to: NaiveDate,
    by: Option<String>,
    limit: Option<usize>,
    #[serde(default)]
    filter: FilterArgs,
}

/// Totals only (the per-interval series is dropped to keep the answer
/// short); the service already sorts by expenses, largest first.
async fn spending_breakdown(
    state: &AppState,
    ctx: &HouseholdCtx,
    args: BreakdownArgs,
) -> ToolResult {
    let query = ReportQuery {
        from: args.from,
        to: args.to,
        interval: Interval::Year,
        scope: Scope::Household,
    };
    let filter = args.filter.into_filter()?;
    let reports = &state.app.reports;
    let report = match args.by.as_deref().unwrap_or("category") {
        "category" => reports.by_category(ctx, &query, &filter).await,
        "tag" => reports.by_tag(ctx, &query, &filter).await,
        "counterparty" => reports.by_counterparty(ctx, &query, &filter).await,
        other => {
            return Err(format!(
                "`by` must be category, tag or counterparty, not {other:?}"
            ));
        }
    }
    .map_err(app_error)?;
    let limit = args.limit.unwrap_or(DEFAULT_BREAKDOWN_LIMIT).clamp(1, 200);
    let currencies: Vec<Value> = report
        .currencies
        .into_iter()
        .map(|currency| {
            let more = currency.items.len().saturating_sub(limit);
            let items: Vec<Value> = currency
                .items
                .into_iter()
                .take(limit)
                .map(|item| {
                    json!({
                        "id": item.id.unwrap_or_else(|| "none".to_string()),
                        "name": item.name,
                        "expenses": item.expenses,
                        "income": item.income,
                    })
                })
                .collect();
            json!({ "currency": currency.currency, "items": items, "more_items": more })
        })
        .collect();
    Ok(json!({ "range": { "from": args.from, "to": args.to }, "currencies": currencies }))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct YearOverYearArgs {
    years: Option<u32>,
    metric: Option<String>,
    category_id: Option<String>,
}

async fn year_over_year(
    state: &AppState,
    ctx: &HouseholdCtx,
    args: YearOverYearArgs,
) -> ToolResult {
    let metric = Metric::parse(args.metric.as_deref().unwrap_or("expenses")).map_err(app_error)?;
    let category = match args.category_id {
        None => None,
        Some(text) if text == "none" => Some(None),
        Some(id) => Some(Some(id)),
    };
    let query = YearOverYearQuery {
        years: args.years.unwrap_or(3),
        metric,
        category,
        scope: Scope::Household,
    };
    let today = state
        .app
        .identity
        .household_today(ctx)
        .await
        .map_err(app_error)?;
    let report = state.app.reports.year_over_year(ctx, today, &query).await;
    to_json(report.map_err(app_error)?)
}
