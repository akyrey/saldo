//! The earlier payment a capture copies from: the last one between the
//! named account and the payee, else the payee's last one, or the last one
//! whose description is the typed text. Each lookup finds a split ID first
//! (cheap, through an index); [`load`] then reads what is copied.

use sqlx::SqliteConnection;

use super::NamedRef;
use crate::ctx::HouseholdCtx;
use crate::error::AppError;

/// What an earlier payment had.
pub(super) struct History {
    pub own_account_id: String,
    pub payee_id: String,
    pub category: Option<NamedRef>,
    pub budget: Option<NamedRef>,
    pub tags: Vec<NamedRef>,
    pub description: String,
}

// A unary `+` stops SQLite from picking an index for that column: without
// table statistics it would otherwise walk `splits_household_date` (every
// split of the household) to avoid sorting a handful of rows.

/// What a lookup searches with. `kind` is `withdrawal` or `deposit`; for a
/// deposit the payee (payer) is the source and the own account the
/// destination.
pub(super) struct Wanted<'a> {
    pub kind: &'a str,
    pub payee_kind: &'a str,
    pub own_account_id: Option<&'a str>,
}

/// The last payment to `payee_id`, preferring one from the named account.
pub(super) async fn by_payee(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    wanted: &Wanted<'_>,
    payee_id: &str,
) -> Result<Option<History>, AppError> {
    let mut found = None;
    if let Some(own) = wanted.own_account_id {
        found = last_between(conn, ctx, wanted.kind, own, payee_id).await?;
    }
    if found.is_none() {
        found = last_to(conn, ctx, wanted.kind, payee_id).await?;
    }
    match found {
        Some(id) => load(conn, ctx, &id).await,
        None => Ok(None),
    }
}

/// The last payment described as `text` (ignoring ASCII case) to an active
/// payee, preferring one from the named account.
pub(super) async fn by_description(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    wanted: &Wanted<'_>,
    text: &str,
) -> Result<Option<History>, AppError> {
    let household_id = ctx.household_id.to_string();
    let text = text.trim();
    let id = sqlx::query_scalar!(
        r#"SELECT s.id FROM splits s
           JOIN accounts a ON a.id = (CASE WHEN s.kind = 'deposit' THEN s.source_account_id
                                           ELSE s.destination_account_id END)
           WHERE s.household_id = ?1 AND s.description = ?2 COLLATE NOCASE AND s.kind = ?3
             AND a.active = 1 AND a.type = ?4
           ORDER BY (CASE WHEN s.kind = 'deposit' THEN s.destination_account_id
                          ELSE s.source_account_id END) IS ?5 DESC,
                    +s.date DESC, s.created_at DESC, s.id DESC
           LIMIT 1"#,
        household_id,
        text,
        wanted.kind,
        wanted.payee_kind,
        wanted.own_account_id,
    )
    .fetch_optional(&mut *conn)
    .await?;
    match id {
        Some(id) => load(conn, ctx, &id).await,
        None => Ok(None),
    }
}

/// The newest split of `kind` between the own account and the payee.
async fn last_between(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    kind: &str,
    own_id: &str,
    payee_id: &str,
) -> Result<Option<String>, AppError> {
    let household_id = ctx.household_id.to_string();
    let (source, destination) = if kind == "deposit" {
        (payee_id, own_id)
    } else {
        (own_id, payee_id)
    };
    let id = sqlx::query_scalar!(
        "SELECT id FROM splits
         WHERE +household_id = ?1 AND kind = ?2 AND source_account_id = ?3
           AND destination_account_id = ?4
         ORDER BY date DESC, created_at DESC, id DESC
         LIMIT 1",
        household_id,
        kind,
        source,
        destination,
    )
    .fetch_optional(&mut *conn)
    .await?;
    Ok(id)
}

/// The newest split of `kind` with the payee, from any account.
async fn last_to(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    kind: &str,
    payee_id: &str,
) -> Result<Option<String>, AppError> {
    let household_id = ctx.household_id.to_string();
    let id = sqlx::query_scalar!(
        "SELECT id FROM splits
         WHERE household_id = ?1 AND kind = ?2
           AND (CASE WHEN kind = 'deposit' THEN source_account_id
                     ELSE destination_account_id END) = ?3
         ORDER BY date DESC, created_at DESC, id DESC
         LIMIT 1",
        household_id,
        kind,
        payee_id,
    )
    .fetch_optional(&mut *conn)
    .await?;
    Ok(id)
}

/// What the split `id` had: its accounts, category, budget, tags and
/// description.
async fn load(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    id: &str,
) -> Result<Option<History>, AppError> {
    let household_id = ctx.household_id.to_string();
    let row = sqlx::query!(
        r#"SELECT CASE WHEN s.kind = 'deposit' THEN s.destination_account_id
                       ELSE s.source_account_id END AS "own_account_id!: String",
                  CASE WHEN s.kind = 'deposit' THEN s.source_account_id
                       ELSE s.destination_account_id END AS "payee_id!: String",
                  s.description, c.id AS "category_id?", c.name AS "category_name?",
                  b.id AS "budget_id?", b.name AS "budget_name?"
           FROM splits s
           LEFT JOIN categories c ON c.id = s.category_id
           LEFT JOIN budgets b ON b.id = s.budget_id
           WHERE s.household_id = ?1 AND s.id = ?2"#,
        household_id,
        id,
    )
    .fetch_optional(&mut *conn)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let tags = sqlx::query!(
        "SELECT t.id, t.name FROM split_tags st
         JOIN tags t ON t.id = st.tag_id
         WHERE st.split_id = ?1 AND t.household_id = ?2
         ORDER BY t.name, t.id",
        id,
        household_id,
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(Some(History {
        own_account_id: row.own_account_id,
        payee_id: row.payee_id,
        category: named(row.category_id, row.category_name),
        budget: named(row.budget_id, row.budget_name),
        tags: tags
            .into_iter()
            .map(|t| NamedRef {
                id: t.id,
                name: t.name,
            })
            .collect(),
        description: row.description,
    }))
}

/// A reference when both parts are there (a `LEFT JOIN` found the row).
fn named(id: Option<String>, name: Option<String>) -> Option<NamedRef> {
    Some(NamedRef {
        id: id?,
        name: name?,
    })
}
