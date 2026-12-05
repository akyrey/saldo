//! Merging categories: every reference to a source category moves to the
//! target, then the source is deleted. A category ID is stored in transaction
//! splits, recurrence splits, transaction templates (JSON), rule triggers and
//! actions, statement import lines, saved views (JSON filters) and Firefly
//! import references.
//!
//! Like tag merging, the splits are updated in place with one SQL statement:
//! rules do not run again and no `transaction.updated` events are written;
//! one `category.merged` event per source covers all the moved references.

use std::collections::HashSet;

use saldo_core::CategoryId;
use serde::Serialize;
use serde_json::Value;
use sqlx::SqliteConnection;

use super::{CategoryService, CategoryView, find};
use crate::clock::format_timestamp;
use crate::ctx::{HouseholdCtx, Origin};
use crate::error::AppError;
use crate::events::{NewEvent, append_event};

/// Fold `sources` into `into`.
#[derive(Debug, Clone)]
pub struct CategoryMerge {
    pub into: CategoryId,
    pub sources: Vec<CategoryId>,
}

/// The outcome of a merge: the target as saved and how many transaction
/// splits moved to it.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct CategoryMergeView {
    pub category: CategoryView,
    pub splits_moved: i64,
}

/// The data of a `category.merged` event, one per source category.
#[derive(Serialize)]
struct Merged<'a> {
    source: &'a CategoryView,
    into: &'a CategoryView,
    /// Splits that carried the source category.
    splits: i64,
}

impl CategoryService {
    /// Runs the merge in one transaction. The target keeps its name and
    /// takes a source's notes and colour where it has none.
    pub async fn merge(
        &self,
        ctx: &HouseholdCtx,
        origin: Origin,
        merge: CategoryMerge,
    ) -> Result<CategoryMergeView, AppError> {
        check(&merge)?;
        let mut tx = crate::db::begin(&self.pool).await?;
        let target_id = merge.into.to_string();
        find(&mut tx, ctx, &target_id).await?;
        let mut splits_moved = 0;
        for source_id in &merge.sources {
            let source = find(&mut tx, ctx, &source_id.to_string()).await?;
            let splits = move_references(&mut tx, ctx, &source.id, &target_id).await?;
            self.absorb(&mut tx, ctx, &source, &target_id).await?;
            let target = find(&mut tx, ctx, &target_id).await?;
            let data = Merged {
                source: &source,
                into: &target,
                splits,
            };
            let event =
                NewEvent::new(&*self.clock, "category", "merged", source.id.clone(), &data)?;
            append_event(&mut tx, ctx, origin, event).await?;
            splits_moved += splits;
        }
        let category = find(&mut tx, ctx, &target_id).await?;
        tx.commit().await?;
        Ok(CategoryMergeView {
            category,
            splits_moved,
        })
    }

    /// Gives the target the source's notes and colour where it has none,
    /// then deletes the source.
    async fn absorb(
        &self,
        conn: &mut SqliteConnection,
        ctx: &HouseholdCtx,
        source: &CategoryView,
        target_id: &str,
    ) -> Result<(), AppError> {
        let (household_id, now) = (
            ctx.household_id.to_string(),
            format_timestamp(self.clock.now()),
        );
        sqlx::query!(
            "UPDATE categories SET notes = coalesce(notes, ?), color = coalesce(color, ?),
                 updated_at = ?
             WHERE household_id = ? AND id = ?",
            source.notes,
            source.color,
            now,
            household_id,
            target_id,
        )
        .execute(&mut *conn)
        .await?;
        sqlx::query!(
            "DELETE FROM categories WHERE household_id = ? AND id = ?",
            household_id,
            source.id,
        )
        .execute(&mut *conn)
        .await?;
        Ok(())
    }
}

/// At least one source, and no category named twice (which also rules out
/// merging a category into itself).
fn check(merge: &CategoryMerge) -> Result<(), AppError> {
    if merge.sources.is_empty() {
        return Err(AppError::invalid(
            "sources",
            "name at least one category to merge",
        ));
    }
    let mut seen = HashSet::new();
    // `insert` returns false when the value was already in the set.
    let all_new = std::iter::once(&merge.into)
        .chain(&merge.sources)
        .all(|id| seen.insert(*id));
    if !all_new {
        return Err(AppError::invalid(
            "sources",
            "each category may appear only once",
        ));
    }
    Ok(())
}

async fn move_references(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    source: &str,
    target: &str,
) -> Result<i64, AppError> {
    let splits = move_split_categories(&mut *conn, ctx, source, target).await?;
    move_template_categories(&mut *conn, ctx, source, target).await?;
    move_rule_references(&mut *conn, ctx, source, target).await?;
    move_other_references(&mut *conn, ctx, source, target).await?;
    Ok(splits)
}

/// Transaction and recurrence splits; returns how many transaction splits moved.
async fn move_split_categories(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    source: &str,
    target: &str,
) -> Result<i64, AppError> {
    let household_id = ctx.household_id.to_string();
    let moved = sqlx::query!(
        "UPDATE splits SET category_id = ? WHERE household_id = ? AND category_id = ?",
        target,
        household_id,
        source,
    )
    .execute(&mut *conn)
    .await?
    .rows_affected();
    sqlx::query!(
        "UPDATE recurrence_splits SET category_id = ? WHERE household_id = ? AND category_id = ?",
        target,
        household_id,
        source,
    )
    .execute(&mut *conn)
    .await?;
    // A household never holds anywhere near i64::MAX splits.
    Ok(i64::try_from(moved).unwrap_or(i64::MAX))
}

/// Templates keep the category ID inside each split object, so the JSON is
/// rewritten in Rust rather than in SQL.
async fn move_template_categories(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    source: &str,
    target: &str,
) -> Result<(), AppError> {
    let household_id = ctx.household_id.to_string();
    let rows = sqlx::query!(
        "SELECT id, splits FROM transaction_templates
         WHERE household_id = ? AND instr(splits, ?) > 0",
        household_id,
        source,
    )
    .fetch_all(&mut *conn)
    .await?;
    for row in rows {
        let splits: Value = serde_json::from_str(&row.splits)
            .map_err(|e| AppError::Internal(format!("corrupt template splits: {e}")))?;
        let rewritten = replace_in_splits(splits, source, target).to_string();
        sqlx::query!(
            "UPDATE transaction_templates SET splits = ? WHERE household_id = ? AND id = ?",
            rewritten,
            household_id,
            row.id,
        )
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

async fn move_rule_references(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    source: &str,
    target: &str,
) -> Result<(), AppError> {
    let household_id = ctx.household_id.to_string();
    sqlx::query!(
        "UPDATE rule_triggers SET value = ? WHERE kind = 'category_is' AND value = ?
           AND rule_id IN (SELECT id FROM rules WHERE household_id = ?)",
        target,
        source,
        household_id,
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE rule_actions SET value = ? WHERE kind = 'set_category' AND value = ?
           AND rule_id IN (SELECT id FROM rules WHERE household_id = ?)",
        target,
        source,
        household_id,
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Statement import lines, saved views and Firefly import references.
async fn move_other_references(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    source: &str,
    target: &str,
) -> Result<(), AppError> {
    let household_id = ctx.household_id.to_string();
    sqlx::query!(
        "UPDATE statement_lines SET category_id = ? WHERE category_id = ?
           AND import_id IN (SELECT id FROM statement_imports WHERE household_id = ?)",
        target,
        source,
        household_id,
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE saved_views SET filters = json_set(filters, '$.category_id', ?)
         WHERE household_id = ? AND json_extract(filters, '$.category_id') = ?",
        target,
        household_id,
        source,
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE external_refs SET local_id = ?
         WHERE household_id = ? AND entity_type = 'category' AND local_id = ?",
        target,
        household_id,
        source,
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A copy of a template's splits with `source` replaced by `target` in each
/// split's `category_id`.
fn replace_in_splits(splits: Value, source: &str, target: &str) -> Value {
    match splits {
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|split| replace_in_split(split, source, target))
                .collect(),
        ),
        other => other,
    }
}

fn replace_in_split(split: Value, source: &str, target: &str) -> Value {
    let Value::Object(mut fields) = split else {
        return split;
    };
    if fields.get("category_id").and_then(Value::as_str) == Some(source) {
        fields.insert("category_id".to_string(), Value::from(target));
    }
    Value::Object(fields)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use uuid::Uuid;

    fn category(n: u128) -> CategoryId {
        CategoryId(Uuid::from_u128(n))
    }

    #[test]
    fn templates_get_the_target_and_keep_other_fields() {
        let splits = json!([
            { "category_id": "s", "amount": "3" },
            { "category_id": "x" },
            { "amount": "1" },
            "not an object"
        ]);
        assert_eq!(
            replace_in_splits(splits, "s", "t"),
            json!([
                { "category_id": "t", "amount": "3" },
                { "category_id": "x" },
                { "amount": "1" },
                "not an object"
            ])
        );
        assert_eq!(replace_in_splits(json!({}), "s", "t"), json!({}));
    }

    #[test]
    fn merges_need_sources_and_distinct_categories() {
        let merge = |into, sources| CategoryMerge { into, sources };
        assert!(check(&merge(category(1), vec![category(2), category(3)])).is_ok());
        for bad in [
            merge(category(1), vec![]),
            merge(category(1), vec![category(1)]),
            merge(category(1), vec![category(2), category(2)]),
        ] {
            assert!(
                matches!(check(&bad), Err(AppError::Invalid { .. })),
                "{bad:?}"
            );
        }
    }
}
