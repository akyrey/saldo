//! The tools the MCP server offers: name, description and JSON Schema of
//! the arguments, as `tools/list` returns them. [`READ_NAMES`] only read;
//! [`WRITE_NAMES`] change data and are described in [`describe_write`].

use saldo_app::categories::CATEGORY_COLORS;
use serde_json::{Value, json};

/// The tools that only read, in the order `tools/list` shows them.
pub const READ_NAMES: [&str; 14] = [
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

/// The tools that change data, listed after the read-only ones.
pub const WRITE_NAMES: [&str; 9] = [
    "create_category",
    "update_category",
    "delete_category",
    "merge_categories",
    "create_tag",
    "update_tag",
    "delete_tag",
    "merge_tags",
    "update_transactions",
];

pub fn exists(name: &str) -> bool {
    READ_NAMES.contains(&name) || WRITE_NAMES.contains(&name)
}

pub fn definitions() -> Vec<Value> {
    let reads = READ_NAMES.iter().map(|name| {
        let (description, schema) = describe(name);
        let annotations = json!({ "readOnlyHint": true, "openWorldHint": false });
        definition(name, description, schema, annotations)
    });
    let writes = WRITE_NAMES.iter().map(|name| {
        let (description, schema) = describe_write(name);
        // Deleting and merging remove something; the others only add or edit.
        let destructive = name.starts_with("delete_") || name.starts_with("merge_");
        let annotations = json!({
            "readOnlyHint": false,
            "destructiveHint": destructive,
            "idempotentHint": false,
            "openWorldHint": false,
        });
        definition(name, description, schema, annotations)
    });
    reads.chain(writes).collect()
}

fn definition(name: &str, description: &str, schema: Value, annotations: Value) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": schema,
        "annotations": annotations,
    })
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
             span, largest expenses first, one list per currency. `none` is the bucket without one. \
             `filter` narrows it to matching transactions.",
            object(
                json!({
                    "from": date("First date, inclusive."),
                    "to": date("Last date, inclusive."),
                    "by": { "type": "string", "enum": ["category", "tag", "counterparty"], "default": "category" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200, "default": 30 },
                    "filter": super::filters::filter_schema(),
                }),
                &["from", "to"],
            ),
        ),
        "cash_flow" => {
            let mut schema = report_schema();
            schema["properties"]["filter"] = super::filters::filter_schema();
            (
                "Income, expenses, net and savings rate (basis points) per interval and in \
                 total; `filter` narrows it to matching transactions.",
                schema,
            )
        }
        "net_worth" => (
            "Net worth (assets minus liabilities in net worth) at the end of each interval.",
            report_schema(),
        ),
        "budget_vs_actual" => (
            "Per budget: amount budgeted and spent per interval and in total. Spent is \
             withdrawals minus deposits booked on the budget (money paid back), so it can be \
             negative. An expense with a foreign amount counts in the currency of the budget's limit, or else in the primary \
             currency.",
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
             planned transactions, savings, payments that repeated in past months and \
             what each category usually costs for the rest of the month, with the breakdown.",
            object(json!({}), &[]),
        ),
        _ => ("", object(json!({}), &[])),
    }
}

fn describe_write(name: &str) -> (&'static str, Value) {
    match name {
        "create_category" => (
            "Creates a category. Names are unique in the household.",
            object(
                json!({
                    "name": { "type": "string" },
                    "notes": { "type": "string" },
                    "color": color(),
                }),
                &["name"],
            ),
        ),
        "update_category" => (
            "Renames a category or changes its notes or colour. A field left out is kept; \
             `null` clears the notes or the colour.",
            object(
                json!({
                    "id": id("The category."),
                    "name": { "type": "string" },
                    "notes": { "type": ["string", "null"] },
                    "color": { "anyOf": [color(), { "type": "null" }] },
                }),
                &["id"],
            ),
        ),
        "delete_category" => (
            "Deletes a category; its transactions are left uncategorised. To keep them in \
             another category, use merge_categories instead.",
            object(json!({ "id": id("The category.") }), &["id"]),
        ),
        "merge_categories" => (
            "Moves every transaction, recurrence, template, rule and saved view from the \
             source categories to `into`, then deletes the sources. `into` keeps its name.",
            merge_schema("category"),
        ),
        "create_tag" => (
            "Creates a tag. Names are unique in the household, ignoring case.",
            object(
                json!({ "name": { "type": "string" }, "description": { "type": "string" } }),
                &["name"],
            ),
        ),
        "update_tag" => (
            "Renames a tag or changes its description. A field left out is kept; `null` \
             clears the description.",
            object(
                json!({
                    "id": id("The tag."),
                    "name": { "type": "string" },
                    "description": { "type": ["string", "null"] },
                }),
                &["id"],
            ),
        ),
        "delete_tag" => (
            "Deletes a tag and removes it from every transaction. To keep it on them under \
             another tag, use merge_tags instead.",
            object(json!({ "id": id("The tag.") }), &["id"]),
        ),
        "merge_tags" => (
            "Moves every use of the source tags to `into`, then deletes the sources. `into` \
             keeps its name.",
            merge_schema("tag"),
        ),
        "update_transactions" => (
            "Sets the category or budget, or adds or removes tags, on every split of 1 to 200 \
             transaction groups (`group_id` from search_transactions), all or nothing. A field \
             left out is kept; `null` clears the category or budget. The budget is set only on \
             withdrawals and deposits. Rules run on each changed group, as for an edit by hand.",
            object(
                json!({
                    "group_ids": {
                        "type": "array", "items": id("A transaction group."),
                        "minItems": 1, "maxItems": 200, "uniqueItems": true,
                    },
                    "category_id": { "type": ["string", "null"], "format": "uuid" },
                    "budget_id": { "type": ["string", "null"], "format": "uuid" },
                    "add_tag_ids": { "type": "array", "items": id("A tag.") },
                    "remove_tag_ids": { "type": "array", "items": id("A tag.") },
                }),
                &["group_ids"],
            ),
        ),
        _ => ("", object(json!({}), &[])),
    }
}

fn merge_schema(what: &str) -> Value {
    object(
        json!({
            "into": id(&format!("The {what} to keep.")),
            "sources": {
                "type": "array", "items": id(&format!("A {what} to fold in and delete.")),
                "minItems": 1, "uniqueItems": true,
            },
        }),
        &["into", "sources"],
    )
}

fn color() -> Value {
    json!({ "type": "string", "enum": CATEGORY_COLORS })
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
        assert_eq!(definitions().len(), READ_NAMES.len() + WRITE_NAMES.len());
        assert!(exists("cash_flow"));
        assert!(exists("merge_categories"));
        assert!(!exists("delete_everything"));
    }
}
