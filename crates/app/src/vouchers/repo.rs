//! SQL for `voucher_plans`. Every function filters by household.

use sqlx::SqliteConnection;

use crate::error::AppError;

/// A `voucher_plans` row as stored. `face_values` is the JSON array of minor
/// units.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PlanRow {
    pub account_id: String,
    pub remainder_account_id: String,
    pub face_values: String,
    pub max_per_payment: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
}

pub(crate) async fn plan(
    conn: &mut SqliteConnection,
    household_id: &str,
    account_id: &str,
) -> Result<Option<PlanRow>, AppError> {
    let row = sqlx::query_as!(
        PlanRow,
        r#"SELECT account_id AS "account_id!", remainder_account_id, face_values,
                  max_per_payment, created_at, updated_at
           FROM voucher_plans WHERE household_id = ? AND account_id = ?"#,
        household_id,
        account_id,
    )
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row)
}

/// Every plan of the household, by voucher account name.
pub(crate) async fn plans(
    conn: &mut SqliteConnection,
    household_id: &str,
) -> Result<Vec<PlanRow>, AppError> {
    let rows = sqlx::query_as!(
        PlanRow,
        r#"SELECT p.account_id AS "account_id!", p.remainder_account_id, p.face_values,
                  p.max_per_payment, p.created_at, p.updated_at
           FROM voucher_plans p
           JOIN accounts a ON a.household_id = p.household_id AND a.id = p.account_id
           WHERE p.household_id = ?
           ORDER BY a.sort_order, a.name"#,
        household_id,
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows)
}

/// Inserts the plan or replaces every field but `created_at`.
pub(crate) async fn upsert(
    conn: &mut SqliteConnection,
    household_id: &str,
    row: &PlanRow,
) -> Result<(), AppError> {
    sqlx::query!(
        "INSERT INTO voucher_plans (account_id, household_id, remainder_account_id,
            face_values, max_per_payment, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (account_id) DO UPDATE SET
            remainder_account_id = excluded.remainder_account_id,
            face_values = excluded.face_values,
            max_per_payment = excluded.max_per_payment,
            updated_at = excluded.updated_at",
        row.account_id,
        household_id,
        row.remainder_account_id,
        row.face_values,
        row.max_per_payment,
        row.created_at,
        row.updated_at,
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub(crate) async fn delete(
    conn: &mut SqliteConnection,
    household_id: &str,
    account_id: &str,
) -> Result<(), AppError> {
    sqlx::query!(
        "DELETE FROM voucher_plans WHERE household_id = ? AND account_id = ?",
        household_id,
        account_id,
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Whether some plan books its rest on `account_id`.
pub(crate) async fn pays_rest(
    conn: &mut SqliteConnection,
    household_id: &str,
    account_id: &str,
) -> Result<bool, AppError> {
    let found = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM voucher_plans
                          WHERE household_id = ? AND remainder_account_id = ?) AS "found!: bool""#,
        household_id,
        account_id,
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(found)
}
