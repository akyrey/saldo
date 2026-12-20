//! Creating a line like an existing transaction: the line keeps its own date
//! and amount, and takes the reference split's counterparty when it is chosen
//! and its description, category, budget, bill and tags on commit.

use serde_json::Value;
use sqlx::SqliteConnection;

use super::classify::money_out;
use super::import_repo::LineRow;
use crate::error::{AppError, parse_stored};
use crate::transactions::SplitInput;

/// The existing split a line is created like.
#[derive(Debug)]
pub(super) struct Reference {
    kind: String,
    pub description: String,
    source_account_id: String,
    destination_account_id: String,
    category_id: Option<String>,
    budget_id: Option<String>,
    bill_id: Option<String>,
}

pub(super) async fn find(
    conn: &mut SqliteConnection,
    household_id: &str,
    split_id: &str,
) -> Result<Option<Reference>, AppError> {
    Ok(sqlx::query_as!(
        Reference,
        "SELECT kind, description, source_account_id, destination_account_id, category_id,
                budget_id, bill_id
         FROM splits WHERE household_id = ? AND id = ?",
        household_id,
        split_id
    )
    .fetch_optional(&mut *conn)
    .await?)
}

/// Makes `split_id` the line's reference (`None` clears it). The line takes
/// the reference's counterparty, unless that is archived, and stops using an
/// Amazon or PayPal proposal, so the reference's description is booked.
pub(super) async fn choose(
    conn: &mut SqliteConnection,
    household_id: &str,
    account_id: &str,
    line: &mut LineRow,
    split_id: Option<String>,
) -> Result<(), AppError> {
    let Some(id) = split_id else {
        line.reference_split_id = None;
        line.reference_description = None;
        return Ok(());
    };
    let reference = find(conn, household_id, &id).await?.ok_or_else(|| {
        AppError::invalid("reference_split_id", "not a transaction of this household")
    })?;
    let counterparty = reference
        .counterparty(account_id, line_money_out(line)?)
        .ok_or_else(|| {
            AppError::invalid(
                "reference_split_id",
                "must move money the same way as the line",
            )
        })?;
    if is_active(conn, household_id, counterparty).await? {
        line.counterparty_account_id = Some(counterparty.to_string());
    }
    line.use_proposal = false;
    line.reference_split_id = Some(id);
    line.reference_description = Some(reference.description);
    Ok(())
}

/// Whether the line takes money out, read from the stored row.
fn line_money_out(line: &LineRow) -> Result<bool, AppError> {
    let parts: Vec<Value> = serde_json::from_str(&line.parts)
        .map_err(|e| AppError::Internal(format!("stored line: {e}")))?;
    let first_part = parts.first().and_then(|p| p["amount_minor"].as_i64());
    Ok(money_out(line.amount_minor, first_part))
}

async fn is_active(
    conn: &mut SqliteConnection,
    household_id: &str,
    account_id: &str,
) -> Result<bool, AppError> {
    let found = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM accounts WHERE household_id = ? AND id = ? AND active = 1",
        household_id,
        account_id
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(found > 0)
}

impl Reference {
    /// The other side for a line of `account_id`, or `None` when the split
    /// does not fit it: money going the other way, a transfer between other
    /// accounts, an opening balance or a reconciliation. A withdrawal or
    /// deposit of another account fits (the same shop, another card).
    fn counterparty(&self, account_id: &str, money_out: bool) -> Option<&str> {
        let (source, destination) = (&self.source_account_id, &self.destination_account_id);
        match (self.kind.as_str(), money_out) {
            ("withdrawal", true) => Some(destination),
            ("deposit", false) => Some(source),
            ("transfer", true) if source == account_id => Some(destination),
            ("transfer", false) if destination == account_id => Some(source),
            _ => None,
        }
    }
}

/// Gives the new splits the reference's category (unless the line has its
/// own), bill and tags, and its budget on a withdrawal or deposit
/// (`takes_budget`: the counterparty may have been changed since the
/// reference was chosen).
pub(super) async fn apply(
    conn: &mut SqliteConnection,
    split_id: &str,
    reference: &Reference,
    takes_budget: bool,
    splits: Vec<SplitInput>,
) -> Result<Vec<SplitInput>, AppError> {
    let category = reference
        .category_id
        .as_deref()
        .map(parse_stored)
        .transpose()?;
    let bill_id = reference.bill_id.as_deref().map(parse_stored).transpose()?;
    let budget_id = reference
        .budget_id
        .as_deref()
        .filter(|_| takes_budget)
        .map(parse_stored)
        .transpose()?;
    let tag_ids = sqlx::query_scalar!(
        "SELECT tag_id FROM split_tags WHERE split_id = ? ORDER BY tag_id",
        split_id
    )
    .fetch_all(&mut *conn)
    .await?
    .iter()
    .map(|id| parse_stored(id))
    .collect::<Result<Vec<_>, AppError>>()?;
    Ok(splits
        .into_iter()
        .map(|split| SplitInput {
            category_id: split.category_id.or(category),
            budget_id,
            bill_id,
            tag_ids: tag_ids.clone(),
            ..split
        })
        .collect())
}
