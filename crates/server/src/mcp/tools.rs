//! The tools the MCP server offers: name, description and JSON Schema of
//! the arguments, as `tools/list` returns them. All of them only read.

use serde_json::{Value, json};

/// Every tool name, in the order `tools/list` shows them.
pub const NAMES: [&str; 14] = [
    "household_info",
    "needs_attention",
    "list_accounts",
    "list_categories",
    "list_tags",
    "list_budgets",
    "list_bills",
    "search_transactions",
    "spending_breakdown",
    "cash_flow",
    "net_worth",
    "budget_vs_actual",
    "year_over_year",
    "safe_to_spend",
];

pub fn exists(name: &str) -> bool {
    NAMES.contains(&name)
}

pub fn definitions() -> Vec<Value> {
    NAMES
        .iter()
        .map(|name| {
            let (description, schema) = describe(name);
            json!({
                "name": name,
                "description": description,
                "inputSchema": schema,
                "annotations": { "readOnlyHint": true, "openWorldHint": false },
            })
        })
        .collect()
}

fn describe(name: &str) -> (&'static str, Value) {
    match name {
        "household_info" => (
            "Today's date in the household's timezone, the household name and its primary currency.",
            object(json!({}), &[]),
        ),
        "needs_attention" => (
            "What needs a decision: uncategorised transactions of the last 90 days, overdue \
             bills, statement imports left in draft, accounts not reconciled for 45 days; also \
             the bills still due this month (not counted in the total).",
            object(json!({}), &[]),
        ),
        "list_accounts" => (
            "Accounts with their current balance. Without `type` or `q`, lists asset and \
             liability accounts (the household's own money). Expense accounts are payees, \
             revenue accounts are payers.",
            object(
                json!({
                    "type": { "type": "string", "enum": ["asset", "liability", "expense", "revenue"] },
                    "q": { "type": "string", "description": "Part of the name, ignoring case." },
                    "include_inactive": { "type": "boolean", "default": false },
                }),
                &[],
            ),
        ),
        "list_categories" => ("Every category with its ID.", object(json!({}), &[])),
        "list_tags" => (
            "Tags with their IDs (at most 200), optionally only those whose name contains `q`.",
            object(json!({ "q": { "type": "string" } }), &[]),
        ),
        "list_budgets" => ("Active budgets with their IDs.", object(json!({}), &[])),
        "list_bills" => (
            "Bills (expected recurring payments) with their amount range, frequency and next due date.",
            object(json!({}), &[]),
        ),
        "search_transactions" => (
            "Transactions newest first, one row per split, with account, category and tag names. \
             Every filter is optional and they combine. `total` counts matching transaction groups.",
            object(
                json!({
                    "from": date("First date, inclusive."),
                    "to": date("Last date, inclusive."),
                    "q": { "type": "string", "description": "Text in the description or title." },
                    "account_id": id("An account on either side."),
                    "category_id": { "type": "string", "description": "A category ID, or `none` for uncategorised." },
                    "tag_id": id("A tag."),
                    "budget_id": { "type": "string", "description": "A budget ID, or `none`." },
                    "kind": { "type": "string", "enum": ["withdrawal", "deposit", "transfer", "opening_balance", "reconciliation"] },
                    "amount_min": amount("Smallest split amount."),
                    "amount_max": amount("Largest split amount."),
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 50 },
                }),
                &[],
            ),
        ),
        "spending_breakdown" => (
            "Total expenses and income per category, tag or counterparty (payee or payer) over a \
             span, largest expenses first, one list per currency. `none` is the bucket without one.",
            object(
                json!({
                    "from": date("First date, inclusive."),
                    "to": date("Last date, inclusive."),
                    "by": { "type": "string", "enum": ["category", "tag", "counterparty"], "default": "category" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200, "default": 30 },
                }),
                &["from", "to"],
            ),
        ),
        "cash_flow" => (
            "Income, expenses, net and savings rate (basis points) per interval and in total.",
            report_schema(),
        ),
        "net_worth" => (
            "Net worth (assets minus liabilities in net worth) at the end of each interval.",
            report_schema(),
        ),
        "budget_vs_actual" => (
            "Per budget: amount budgeted and spent per interval and in total.",
            report_schema(),
        ),
        "year_over_year" => (
            "Monthly totals of several calendar years side by side (the last is the current \
             year), with the change against the year before.",
            object(
                json!({
                    "years": { "type": "integer", "minimum": 2, "maximum": 5, "default": 3 },
                    "metric": { "type": "string", "enum": ["expenses", "income", "savings"], "default": "expenses" },
                    "category_id": { "type": "string", "description": "Only this category, or `none` for uncategorised." },
                }),
                &[],
            ),
        ),
        "safe_to_spend" => (
            "How much can still be spent this month in the primary currency, after bills, \
             planned transactions, budgets, savings, payments that repeated in past months and \
             what each category usually costs for the rest of the month, with the breakdown.",
            object(json!({}), &[]),
        ),
        _ => ("", object(json!({}), &[])),
    }
}

fn report_schema() -> Value {
    object(
        json!({
            "from": date("First date, inclusive."),
            "to": date("Last date, inclusive."),
            "interval": { "type": "string", "enum": ["day", "week", "month", "year"], "default": "month" },
        }),
        &["from", "to"],
    )
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn date(description: &str) -> Value {
    json!({ "type": "string", "format": "date", "description": format!("{description} YYYY-MM-DD.") })
}

fn id(description: &str) -> Value {
    json!({ "type": "string", "format": "uuid", "description": description })
}

fn amount(description: &str) -> Value {
    json!({ "type": "string", "description": format!("{description} A decimal string such as \"12.50\", in the primary currency.") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_a_description_and_an_object_schema() {
        for definition in definitions() {
            let name = definition["name"].as_str().unwrap_or_default();
            assert!(
                !definition["description"]
                    .as_str()
                    .unwrap_or_default()
                    .is_empty(),
                "{name}"
            );
            assert_eq!(definition["inputSchema"]["type"], "object", "{name}");
        }
        assert!(exists("cash_flow"));
        assert!(!exists("delete_everything"));
    }
}
