//! The MCP tools that change data: categories, tags, and the category,
//! budget and tags of many transactions at once. They call the same services
//! as the REST API with origin `api`, so each change appends its events and
//! reaches webhooks and live updates like an edit in the web app.

use saldo_app::categories::{CategoryMerge, CategoryUpdate, NewCategory};
use saldo_app::ctx::{HouseholdCtx, Origin};
use saldo_app::tags::{NewTag, TagMerge, TagUpdate};
use saldo_app::transactions::BulkUpdate;
use saldo_core::{BudgetId, CategoryId, GroupId, TagId};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::calls::{ToolResult, app_error, parse, to_json};
use crate::routes::double_option;
use crate::state::AppState;

/// Runs a write tool, or returns `None` when `name` is not one.
pub async fn run(
    state: &AppState,
    ctx: &HouseholdCtx,
    name: &str,
    args: Value,
) -> Option<ToolResult> {
    let result = match name {
        "create_category" => create_category(state, ctx, args).await,
        "update_category" => update_category(state, ctx, args).await,
        "delete_category" => delete_category(state, ctx, args).await,
        "merge_categories" => merge_categories(state, ctx, args).await,
        "create_tag" => create_tag(state, ctx, args).await,
        "update_tag" => update_tag(state, ctx, args).await,
        "delete_tag" => delete_tag(state, ctx, args).await,
        "merge_tags" => merge_tags(state, ctx, args).await,
        "update_transactions" => update_transactions(state, ctx, args).await,
        _ => return None,
    };
    Some(result)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateCategoryArgs {
    name: String,
    notes: Option<String>,
    color: Option<String>,
}

async fn create_category(state: &AppState, ctx: &HouseholdCtx, args: Value) -> ToolResult {
    let args: CreateCategoryArgs = parse(args)?;
    let input = NewCategory {
        name: args.name,
        notes: args.notes,
        color: args.color,
    };
    let created = state.app.categories.create(ctx, Origin::Api, input).await;
    to_json(created.map_err(app_error)?)
}

/// A field left out is kept; `null` clears the notes or the colour.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateCategoryArgs {
    id: Uuid,
    name: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    notes: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    color: Option<Option<String>>,
}

async fn update_category(state: &AppState, ctx: &HouseholdCtx, args: Value) -> ToolResult {
    let args: UpdateCategoryArgs = parse(args)?;
    let update = CategoryUpdate {
        name: args.name,
        notes: args.notes,
        color: args.color,
    };
    let categories = &state.app.categories;
    let updated = categories
        .update(ctx, Origin::Api, CategoryId(args.id), update)
        .await;
    to_json(updated.map_err(app_error)?)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct IdArgs {
    id: Uuid,
}

async fn delete_category(state: &AppState, ctx: &HouseholdCtx, args: Value) -> ToolResult {
    let args: IdArgs = parse(args)?;
    let categories = &state.app.categories;
    let deleted = categories
        .delete(ctx, Origin::Api, CategoryId(args.id))
        .await;
    deleted.map_err(app_error)?;
    Ok(json!({ "deleted": args.id }))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MergeArgs {
    into: Uuid,
    sources: Vec<Uuid>,
}

async fn merge_categories(state: &AppState, ctx: &HouseholdCtx, args: Value) -> ToolResult {
    let args: MergeArgs = parse(args)?;
    let merge = CategoryMerge {
        into: CategoryId(args.into),
        sources: args.sources.into_iter().map(CategoryId).collect(),
    };
    let merged = state.app.categories.merge(ctx, Origin::Api, merge).await;
    to_json(merged.map_err(app_error)?)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateTagArgs {
    name: String,
    description: Option<String>,
}

async fn create_tag(state: &AppState, ctx: &HouseholdCtx, args: Value) -> ToolResult {
    let args: CreateTagArgs = parse(args)?;
    let input = NewTag {
        name: args.name,
        description: args.description,
    };
    let created = state.app.tags.create(ctx, Origin::Api, input).await;
    to_json(created.map_err(app_error)?)
}

/// A field left out is kept; `null` clears the description.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateTagArgs {
    id: Uuid,
    name: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    description: Option<Option<String>>,
}

async fn update_tag(state: &AppState, ctx: &HouseholdCtx, args: Value) -> ToolResult {
    let args: UpdateTagArgs = parse(args)?;
    let update = TagUpdate {
        name: args.name,
        description: args.description,
    };
    let updated = state
        .app
        .tags
        .update(ctx, Origin::Api, TagId(args.id), update)
        .await;
    to_json(updated.map_err(app_error)?)
}

async fn delete_tag(state: &AppState, ctx: &HouseholdCtx, args: Value) -> ToolResult {
    let args: IdArgs = parse(args)?;
    let deleted = state
        .app
        .tags
        .delete(ctx, Origin::Api, TagId(args.id))
        .await;
    deleted.map_err(app_error)?;
    Ok(json!({ "deleted": args.id }))
}

async fn merge_tags(state: &AppState, ctx: &HouseholdCtx, args: Value) -> ToolResult {
    let args: MergeArgs = parse(args)?;
    let merge = TagMerge {
        into: TagId(args.into),
        sources: args.sources.into_iter().map(TagId).collect(),
    };
    let merged = state.app.tags.merge(ctx, Origin::Api, vec![merge]).await;
    let mut targets = merged.map_err(app_error)?;
    // One merge in, one target out.
    match targets.pop() {
        Some(target) => to_json(target),
        None => Err("internal error".to_string()),
    }
}

/// A field left out is kept; `null` clears the category or the budget.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateTransactionsArgs {
    group_ids: Vec<Uuid>,
    #[serde(default, deserialize_with = "double_option")]
    category_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "double_option")]
    budget_id: Option<Option<Uuid>>,
    #[serde(default)]
    add_tag_ids: Vec<Uuid>,
    #[serde(default)]
    remove_tag_ids: Vec<Uuid>,
}

/// The bulk edit of the transaction list. Answers with counts and the IDs
/// of the changed groups rather than the groups themselves, to stay short.
async fn update_transactions(state: &AppState, ctx: &HouseholdCtx, args: Value) -> ToolResult {
    let args: UpdateTransactionsArgs = parse(args)?;
    let update = BulkUpdate {
        group_ids: args.group_ids.into_iter().map(GroupId).collect(),
        category: args.category_id.map(|c| c.map(CategoryId)),
        budget: args.budget_id.map(|b| b.map(BudgetId)),
        add_tags: args.add_tag_ids.into_iter().map(TagId).collect(),
        remove_tags: args.remove_tag_ids.into_iter().map(TagId).collect(),
    };
    let transactions = &state.app.transactions;
    let view = transactions.bulk_update(ctx, Origin::Api, update).await;
    let view = view.map_err(app_error)?;
    let ids: Vec<&str> = view.updated.iter().map(|g| g.id.as_str()).collect();
    Ok(json!({
        "updated": ids.len(),
        "unchanged": view.unchanged,
        "updated_group_ids": ids,
    }))
}
