//! Bulk edit (Phase 14): the same change on many groups, or deleting many,
//! in one database transaction. Each group goes through the normal replace
//! or delete, so ledger rules, rules, bills and events behave exactly as for
//! an edit by hand.

use std::collections::HashSet;

use saldo_core::{BudgetId, CategoryId, GroupId, TagId};
use sqlx::SqliteConnection;

use super::{SplitInput, TransactionGroupView, TransactionService, input_from_view, load_one};
use crate::ctx::{HouseholdCtx, Origin};
use crate::db::json_list;
use crate::error::AppError;
use crate::{budgets, categories, tags};

/// The most groups one bulk request may name.
pub const MAX_BULK_GROUPS: usize = 200;

/// One change applied to many groups. `None` keeps a field; `Some(None)`
/// clears it (a PATCH-like "absent versus null").
#[derive(Debug, Clone, Default)]
pub struct BulkUpdate {
    pub group_ids: Vec<GroupId>,
    /// Set on every split.
    pub category: Option<Option<CategoryId>>,
    /// Set on withdrawal and deposit splits only; other splits cannot have
    /// a budget.
    pub budget: Option<Option<BudgetId>>,
    pub add_tags: Vec<TagId>,
    pub remove_tags: Vec<TagId>,
}

impl BulkUpdate {
    fn has_changes(&self) -> bool {
        self.category.is_some()
            || self.budget.is_some()
            || !self.add_tags.is_empty()
            || !self.remove_tags.is_empty()
    }
}

/// What a bulk update did.
#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct BulkUpdateView {
    /// The groups that changed, as saved (after rules ran), in request order.
    pub updated: Vec<TransactionGroupView>,
    /// How many named groups already matched the change and were not saved.
    pub unchanged: usize,
}

impl TransactionService {
    /// Applies `update` to every named group, all or nothing.
    pub async fn bulk_update(
        &self,
        ctx: &HouseholdCtx,
        origin: Origin,
        update: BulkUpdate,
    ) -> Result<BulkUpdateView, AppError> {
        check_group_ids(&update.group_ids)?;
        check_changes(&update)?;
        let mut tx = crate::db::begin(&self.pool).await?;
        check_references(&mut tx, ctx, &update).await?;
        let mut updated = Vec::new();
        let mut unchanged = 0;
        for (index, id) in update.group_ids.iter().enumerate() {
            let view = load_one(&mut tx, ctx, &id.to_string()).await?;
            let mut input = input_from_view(&view)?;
            // A bulk edit never changes accounts, so archived ones are old
            // history the group already had.
            input.allow_inactive_accounts = true;
            let mut changed = false;
            for split in &mut input.splits {
                let budgeted = takes_budget(&view, split)?;
                changed |= apply(split, budgeted, &update);
            }
            if !changed {
                unchanged += 1;
                continue;
            }
            let saved = self
                .replace_in(&mut tx, ctx, origin, *id, input)
                .await
                .map_err(|e| for_group(index, e))?;
            updated.push(saved);
        }
        tx.commit().await?;
        Ok(BulkUpdateView { updated, unchanged })
    }

    /// Deletes every named group, all or nothing. Returns how many.
    pub async fn bulk_delete(
        &self,
        ctx: &HouseholdCtx,
        origin: Origin,
        group_ids: &[GroupId],
    ) -> Result<usize, AppError> {
        check_group_ids(group_ids)?;
        let mut tx = crate::db::begin(&self.pool).await?;
        for (index, id) in group_ids.iter().enumerate() {
            self.delete_in(&mut tx, ctx, origin, *id)
                .await
                .map_err(|e| for_group(index, e))?;
        }
        tx.commit().await?;
        Ok(group_ids.len())
    }
}

/// 1 to [`MAX_BULK_GROUPS`] IDs, none repeated.
fn check_group_ids(ids: &[GroupId]) -> Result<(), AppError> {
    if ids.is_empty() {
        return Err(AppError::invalid(
            "group_ids",
            "must name at least one group",
        ));
    }
    if ids.len() > MAX_BULK_GROUPS {
        return Err(AppError::invalid(
            "group_ids",
            format!("must name at most {MAX_BULK_GROUPS} groups"),
        ));
    }
    // A HashSet keeps each value once, like `array_unique` in PHP or a Go
    // `map[T]struct{}`; `insert` returns false for a value already there.
    let mut seen = HashSet::new();
    match ids.iter().position(|id| !seen.insert(*id)) {
        Some(index) => Err(AppError::invalid(
            format!("group_ids[{index}]"),
            "is named twice",
        )),
        None => Ok(()),
    }
}

fn check_changes(update: &BulkUpdate) -> Result<(), AppError> {
    if !update.has_changes() {
        return Err(AppError::invalid("changes", "name at least one change"));
    }
    match update
        .remove_tags
        .iter()
        .position(|t| update.add_tags.contains(t))
    {
        Some(index) => Err(AppError::invalid(
            format!("remove_tag_ids[{index}]"),
            "is also in add_tag_ids",
        )),
        None => Ok(()),
    }
}

/// The category, budget and tags exist in the household, checked once
/// here so the error names the request field rather than a split.
async fn check_references(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    update: &BulkUpdate,
) -> Result<(), AppError> {
    if let Some(Some(id)) = update.category {
        let found = categories::existing(conn, ctx, &json_list(&[id.to_string()])?).await?;
        if found.is_empty() {
            return Err(AppError::invalid("category_id", "unknown category"));
        }
    }
    if let Some(Some(id)) = update.budget {
        let found = budgets::existing(conn, ctx, &json_list(&[id.to_string()])?).await?;
        if found.is_empty() {
            return Err(AppError::invalid("budget_id", "unknown budget"));
        }
    }
    // Removing a tag the household does not have is harmless (nothing has
    // it), but adding one must name a real tag.
    let wanted: Vec<String> = update.add_tags.iter().map(ToString::to_string).collect();
    let found = tags::existing(conn, ctx, &json_list(&wanted)?).await?;
    match wanted.iter().position(|id| !found.contains(id)) {
        Some(index) => Err(AppError::invalid(
            format!("add_tag_ids[{index}]"),
            "unknown tag",
        )),
        None => Ok(()),
    }
}

/// Whether the split `input` continues may have a budget: a withdrawal or a
/// deposit, as `SplitKind::takes_budget` says (every split from
/// `input_from_view` names its ID).
fn takes_budget(view: &TransactionGroupView, input: &SplitInput) -> Result<bool, AppError> {
    let id = input.id.map(|id| id.to_string());
    let stored = view
        .splits
        .iter()
        .find(|s| Some(&s.id) == id.as_ref())
        .ok_or_else(|| AppError::Internal("split missing from its group".to_string()))?;
    Ok(matches!(stored.kind.as_str(), "withdrawal" | "deposit"))
}

/// Changes one split in place; true when anything changed.
fn apply(split: &mut SplitInput, budgeted: bool, update: &BulkUpdate) -> bool {
    let mut changed = false;
    if let Some(category) = update.category
        && split.category_id != category
    {
        split.category_id = category;
        changed = true;
    }
    if let Some(budget) = update.budget
        && budgeted
        && split.budget_id != budget
    {
        split.budget_id = budget;
        changed = true;
    }
    for tag in &update.add_tags {
        if !split.tag_ids.contains(tag) {
            split.tag_ids.push(*tag);
            changed = true;
        }
    }
    let before = split.tag_ids.len();
    split.tag_ids.retain(|t| !update.remove_tags.contains(t));
    changed || split.tag_ids.len() != before
}

/// A group's failure names its place in `group_ids`, so the client can
/// point at the transaction that could not be saved.
fn for_group(index: usize, error: AppError) -> AppError {
    let field = format!("group_ids[{index}]");
    match error {
        AppError::Validation(errors) => {
            let messages: Vec<String> = errors.iter().map(ToString::to_string).collect();
            AppError::invalid(field, messages.join("; "))
        }
        AppError::Invalid { message, .. } => AppError::invalid(field, message),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use saldo_core::{AccountId, ValidationError};
    use uuid::Uuid;

    #[test]
    fn errors_of_one_group_name_its_place_in_the_request() {
        let account = AccountId(Uuid::from_u128(7));
        let validation =
            AppError::Validation(vec![ValidationError::AccountInactive { split: 0, account }]);
        let invalid = AppError::invalid("splits[0].amount", "must be positive");

        for (error, message) in [
            (
                validation,
                format!("split 0: account {account} is inactive"),
            ),
            (invalid, "must be positive".to_string()),
        ] {
            match for_group(2, error) {
                AppError::Invalid {
                    field,
                    message: got,
                } => {
                    assert_eq!(field, "group_ids[2]");
                    assert_eq!(got, message);
                }
                other => panic!("expected an invalid field, got {other:?}"),
            }
        }
        assert!(matches!(
            for_group(2, AppError::NotFound),
            AppError::NotFound
        ));
    }
}
