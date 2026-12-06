//! SQL the classification reads: existing transactions, the reconciled-up-to
//! date and the household's accounts.

use chrono::Days;
use saldo_core::matching::written_dates;
use sqlx::SqliteConnection;

use super::enrich::Enrichment;
use super::parse::StatementLine;
use crate::db::json_list;
use crate::error::AppError;

/// How far around the statement's dates existing transactions are loaded:
/// the widest matching window (a week late, two days early) plus a margin.
const LEDGER_MARGIN_DAYS: u64 = 10;

/// A split of a group that touches the account in the date range, unless it
/// is already linked to a line of *this* account's statements (a transfer
/// linked from the other account's statement is still a candidate). Only
/// the first split of a group is recorded as the link, so when the line's
/// amount is not that split's, the line stands for the whole group and the
/// other splits are left out too. Checking an import again keeps the splits its own lines are linked to.
#[derive(Debug, Clone)]
pub(super) struct LedgerRow {
    pub id: String,
    pub group_id: String,
    pub kind: String,
    pub date: String,
    pub amount_minor: i64,
    pub currency_code: String,
    pub source_account_id: String,
    pub destination_account_id: String,
    pub description: String,
}

/// The transactions the lines could match: around every date a line may
/// have been booked on. Splits linked to one of `own_keys` are kept (see
/// [`LedgerRow`]).
pub(super) async fn ledger_around(
    conn: &mut SqliteConnection,
    household_id: &str,
    account_id: &str,
    lines: &[StatementLine],
    enrichments: &[Option<Enrichment>],
    own_keys: &[String],
) -> Result<Vec<LedgerRow>, AppError> {
    // Matched Amazon orders' dates too: the purchase may be booked on one.
    let order_dates = enrichments
        .iter()
        .flatten()
        .flat_map(|e| e.order_dates.iter().copied());
    // And the card dates written in the text, which can be weeks earlier.
    let written = lines
        .iter()
        .flat_map(|l| written_dates(&l.description, l.booked_date));
    let dates = lines
        .iter()
        .flat_map(|l| [l.booked_date, l.accounting_date])
        .chain(order_dates)
        .chain(written);
    let (from, to) = (dates.clone().min(), dates.max());
    let margin = Days::new(LEDGER_MARGIN_DAYS);
    let (Some(from), Some(to)) = (
        from.and_then(|d| d.checked_sub_days(margin)),
        to.and_then(|d| d.checked_add_days(margin)),
    ) else {
        return Ok(Vec::new());
    };
    let (from, to) = (from.to_string(), to.to_string());
    ledger(conn, household_id, account_id, &from, &to, own_keys).await
}

async fn ledger(
    conn: &mut SqliteConnection,
    household_id: &str,
    account_id: &str,
    from: &str,
    to: &str,
    own_keys: &[String],
) -> Result<Vec<LedgerRow>, AppError> {
    let own_keys = json_list(own_keys)?;
    Ok(sqlx::query_as!(
        LedgerRow,
        "SELECT s.id, s.group_id, s.kind, s.date, s.amount_minor, s.currency_code,
                s.source_account_id, s.destination_account_id, s.description
         FROM splits s
         WHERE s.household_id = ?1
           AND s.group_id IN (
               SELECT group_id FROM splits
               WHERE household_id = ?1 AND date BETWEEN ?3 AND ?4
                 AND (source_account_id = ?2 OR destination_account_id = ?2))
           AND NOT EXISTS (
               SELECT 1 FROM splits linked
               JOIN external_refs r ON r.entity_type = 'split' AND r.local_id = linked.id
               WHERE linked.household_id = ?1 AND linked.group_id = s.group_id
                 AND r.household_id = ?1 AND r.source = 'bank-statement'
                 AND substr(r.external_id, 1, length(?2) + 1) = ?2 || ':'
                 AND r.external_id NOT IN (SELECT value FROM json_each(?5))
                 AND (linked.id = s.id OR EXISTS (
                     SELECT 1 FROM statement_lines l
                     JOIN statement_imports i ON i.id = l.import_id
                     WHERE l.ref_key = r.external_id
                       AND i.household_id = ?1 AND i.status = 'committed'
                       AND abs(l.amount_minor) <> linked.amount_minor)))
         ORDER BY s.date, s.group_id, s.position",
        household_id,
        account_id,
        from,
        to,
        own_keys
    )
    .fetch_all(&mut *conn)
    .await?)
}

/// The account's "reconciled up to" date: its latest reconciliation.
pub(super) async fn reconciled_through(
    conn: &mut SqliteConnection,
    household_id: &str,
    account_id: &str,
) -> Result<Option<String>, AppError> {
    Ok(sqlx::query_scalar!(
        "SELECT MAX(statement_date) FROM reconciliations WHERE household_id = ? AND account_id = ?",
        household_id,
        account_id
    )
    .fetch_one(&mut *conn)
    .await?)
}

/// The household's accounts, for proposing counterparties.
#[derive(Debug, Clone)]
pub(super) struct AccountRow {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub iban: Option<String>,
}

pub(super) async fn accounts(
    conn: &mut SqliteConnection,
    household_id: &str,
) -> Result<Vec<AccountRow>, AppError> {
    Ok(sqlx::query_as!(
        AccountRow,
        r#"SELECT id, type AS "kind", name, iban FROM accounts WHERE household_id = ? ORDER BY name, id"#,
        household_id
    )
    .fetch_all(&mut *conn)
    .await?)
}

/// A stored Amazon or PayPal row, for enriching lines (Track D).
#[derive(Debug, Clone)]
pub(super) struct SourceRowRecord {
    pub id: String,
    pub kind: String,
    pub external_id: String,
    pub date: String,
    pub time: Option<String>,
    pub amount_minor: i64,
    pub currency_code: String,
    pub row_kind: String,
    pub group_key: Option<String>,
    pub counterparty: Option<String>,
    pub text: Option<String>,
    pub excluded: bool,
}

/// The household's source rows not yet explaining a transaction (each
/// explains one at most), dated in the range, plus every Amazon item
/// of the orders named in `order_ids` whatever its date (an order ID matches
/// however late the charge came, L19).
pub(super) async fn source_rows(
    conn: &mut SqliteConnection,
    household_id: &str,
    from: &str,
    to: &str,
    order_ids: &[String],
) -> Result<Vec<SourceRowRecord>, AppError> {
    let ids = json_list(order_ids)?;
    Ok(sqlx::query_as!(
        SourceRowRecord,
        r#"SELECT id, kind, external_id, date, time, amount_minor, currency_code, row_kind, group_key,
                  counterparty, text, excluded AS "excluded: bool"
           FROM source_rows
           WHERE household_id = ?1
             AND (date BETWEEN ?2 AND ?3
                  OR (kind = 'amazon_orders' AND group_key IN (SELECT value FROM json_each(?4))))
             AND NOT EXISTS (SELECT 1 FROM source_matches m
                             WHERE m.source_row_id = source_rows.id AND m.split_id IS NOT NULL)
           ORDER BY date, COALESCE(time, ''), rowid"#,
        household_id,
        from,
        to,
        ids
    )
    .fetch_all(&mut *conn)
    .await?)
}

/// The account's splits in the range no source row explains yet (Track E).
pub(super) async fn unexplained_splits(
    conn: &mut SqliteConnection,
    household_id: &str,
    account_id: &str,
    from: &str,
    to: &str,
) -> Result<Vec<LedgerRow>, AppError> {
    Ok(sqlx::query_as!(
        LedgerRow,
        "SELECT s.id, s.group_id, s.kind, s.date, s.amount_minor, s.currency_code,
                s.source_account_id, s.destination_account_id, s.description
         FROM splits s
         WHERE s.household_id = ?1 AND (s.source_account_id = ?2 OR s.destination_account_id = ?2)
           AND s.date BETWEEN ?3 AND ?4 AND s.kind IN ('withdrawal', 'deposit', 'transfer')
           AND NOT EXISTS (SELECT 1 FROM source_matches m WHERE m.split_id = s.id)
         ORDER BY s.date, s.id",
        household_id,
        account_id,
        from,
        to
    )
    .fetch_all(&mut *conn)
    .await?)
}

/// One of the account's splits, if no source row explains it yet.
pub(super) async fn unexplained_split(
    conn: &mut SqliteConnection,
    household_id: &str,
    account_id: &str,
    split_id: &str,
) -> Result<Option<LedgerRow>, AppError> {
    Ok(sqlx::query_as!(
        LedgerRow,
        "SELECT s.id, s.group_id, s.kind, s.date, s.amount_minor, s.currency_code,
                s.source_account_id, s.destination_account_id, s.description
         FROM splits s
         WHERE s.household_id = ?1 AND (s.source_account_id = ?2 OR s.destination_account_id = ?2)
           AND s.id = ?3 AND s.kind IN ('withdrawal', 'deposit', 'transfer')
           AND NOT EXISTS (SELECT 1 FROM source_matches m WHERE m.split_id = s.id)",
        household_id,
        account_id,
        split_id
    )
    .fetch_optional(&mut *conn)
    .await?)
}
