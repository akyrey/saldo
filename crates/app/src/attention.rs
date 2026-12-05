//! "Needs attention" (Phase 14): what wants a decision, in one read-only
//! summary computed per request, plus the bills still due this month for
//! planning. Nothing is stored and no event appended.

use chrono::{Datelike, Days, Months, NaiveDate};
use saldo_core::Money;
use serde::Serialize;
use sqlx::{SqliteConnection, SqlitePool};

use crate::clock::SharedClock;
use crate::ctx::HouseholdCtx;
use crate::currencies;
use crate::error::{AppError, parse_stored};
use crate::identity::today_in;
use crate::page::PageRequest;
use crate::scope::Scope;
use crate::transactions::{TransactionFilter, TransactionService};

/// Uncategorised transactions count from this many days before today.
pub const UNCATEGORISED_DAYS: u64 = 90;
/// An account whose latest reconciliation is older than this is stale.
pub const STALE_RECONCILIATION_DAYS: u64 = 45;
/// The most rows one section lists. Only the uncategorised count is exact;
/// the other sections (and so `total`) stop at this many.
const MAX_ROWS: i64 = 100;

#[derive(Debug, Clone, PartialEq, Serialize, utoipa::ToSchema)]
pub struct AttentionView {
    /// The uncategorised count plus the length of each list, for a badge.
    /// `bills_due_this_month` is not counted: those need no decision yet.
    pub total: i64,
    pub uncategorised: UncategorisedView,
    pub overdue_bills: Vec<OverdueBillView>,
    /// Open periods due from today to the month end (household time),
    /// soonest first; the same shape as an overdue bill.
    pub bills_due_this_month: Vec<OverdueBillView>,
    pub statement_drafts: Vec<StatementDraftView>,
    pub stale_reconciliations: Vec<StaleReconciliationView>,
}

/// Withdrawals and deposits without a category dated `from` to `to`.
#[derive(Debug, Clone, PartialEq, Serialize, utoipa::ToSchema)]
pub struct UncategorisedView {
    pub count: i64,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, utoipa::ToSchema)]
pub struct OverdueBillView {
    pub bill_id: String,
    pub name: String,
    pub period_id: String,
    pub due_date: String,
    pub amount_min: String,
    pub amount_max: String,
    pub currency: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, utoipa::ToSchema)]
pub struct StatementDraftView {
    pub id: String,
    pub account_id: String,
    pub account_name: String,
    pub filename: String,
    pub created_at: String,
    pub line_count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, utoipa::ToSchema)]
pub struct StaleReconciliationView {
    pub account_id: String,
    pub account_name: String,
    pub last_statement_date: String,
    pub days_since: i64,
}

#[derive(Clone)]
pub struct AttentionService {
    pool: SqlitePool,
    clock: SharedClock,
    transactions: TransactionService,
}

impl AttentionService {
    pub fn new(pool: SqlitePool, clock: SharedClock, transactions: TransactionService) -> Self {
        Self {
            pool,
            clock,
            transactions,
        }
    }

    /// The four sections for the caller's household. The scope filters by
    /// account owner; bills belong to the household and are always listed.
    pub async fn summary(
        &self,
        ctx: &HouseholdCtx,
        scope: Scope,
    ) -> Result<AttentionView, AppError> {
        // The transaction list takes its own connection, so this one is
        // acquired only after it (the test database has a single one).
        let today = {
            let mut conn = self.pool.acquire().await?;
            today_in(&mut conn, ctx, &*self.clock).await?
        };
        let uncategorised = self.uncategorised(ctx, scope, today).await?;
        let owner = scope.owner(ctx);
        let mut conn = self.pool.acquire().await?;
        // `MIN` prints as "-262143-01-01", which sorts before any stored date.
        let overdue_bills = open_bills(&mut conn, ctx, NaiveDate::MIN, yesterday(today)?).await?;
        let bills_due_this_month = open_bills(&mut conn, ctx, today, month_end(today)?).await?;
        let statement_drafts = statement_drafts(&mut conn, ctx, owner.as_deref()).await?;
        let stale_reconciliations =
            stale_reconciliations(&mut conn, ctx, owner.as_deref(), today).await?;
        let total = uncategorised.count
            + len(&overdue_bills)
            + len(&statement_drafts)
            + len(&stale_reconciliations);
        Ok(AttentionView {
            total,
            uncategorised,
            overdue_bills,
            bills_due_this_month,
            statement_drafts,
            stale_reconciliations,
        })
    }

    /// Counted with the transaction list's own filter, so the number always
    /// matches the list the page links to.
    async fn uncategorised(
        &self,
        ctx: &HouseholdCtx,
        scope: Scope,
        today: NaiveDate,
    ) -> Result<UncategorisedView, AppError> {
        let from = days_before(today, UNCATEGORISED_DAYS)?;
        let filter = TransactionFilter {
            from: Some(from),
            to: Some(today),
            no_category: true,
            scope,
            ..TransactionFilter::default()
        };
        let page = PageRequest::new(Some(1), Some(1))?;
        let count = self.transactions.list(ctx, &filter, page).await?.total;
        Ok(UncategorisedView {
            count,
            from: from.to_string(),
            to: today.to_string(),
        })
    }
}

fn len<T>(rows: &[T]) -> i64 {
    i64::try_from(rows.len()).unwrap_or(i64::MAX)
}

fn days_before(today: NaiveDate, days: u64) -> Result<NaiveDate, AppError> {
    today
        .checked_sub_days(Days::new(days))
        .ok_or_else(|| AppError::Internal("date out of range".to_string()))
}

fn yesterday(today: NaiveDate) -> Result<NaiveDate, AppError> {
    days_before(today, 1)
}

/// The last day of `today`'s month.
fn month_end(today: NaiveDate) -> Result<NaiveDate, AppError> {
    today
        .with_day(1)
        .and_then(|first| first.checked_add_months(Months::new(1)))
        .and_then(|next| next.checked_sub_days(Days::new(1)))
        .ok_or_else(|| AppError::Internal("date out of range".to_string()))
}

/// Open periods of active bills due `from..=to`, oldest first.
async fn open_bills(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<OverdueBillView>, AppError> {
    let household_id = ctx.household_id.to_string();
    let (from, to) = (from.to_string(), to.to_string());
    let rows = sqlx::query!(
        "SELECT p.id AS period_id, b.id AS bill_id, b.name, p.due_date,
                b.amount_min_minor, b.amount_max_minor, b.currency_code
         FROM bill_periods p JOIN bills b ON b.id = p.bill_id AND b.household_id = p.household_id
         WHERE p.household_id = ? AND p.status = 'open' AND p.due_date >= ? AND p.due_date <= ?
           AND b.active = 1
         ORDER BY p.due_date, b.name LIMIT ?",
        household_id,
        from,
        to,
        MAX_ROWS,
    )
    .fetch_all(&mut *conn)
    .await?;
    let mut bills = Vec::with_capacity(rows.len());
    for row in rows {
        let currency = currencies::find(conn, &row.currency_code, "currency").await?;
        let format = |minor| -> Result<String, AppError> {
            Ok(Money::new(minor, parse_stored(&row.currency_code)?).to_decimal_string(&currency))
        };
        bills.push(OverdueBillView {
            amount_min: format(row.amount_min_minor)?,
            amount_max: format(row.amount_max_minor)?,
            bill_id: row.bill_id,
            name: row.name,
            period_id: row.period_id,
            due_date: row.due_date,
            currency: row.currency_code,
        });
    }
    Ok(bills)
}

/// Statement imports still in draft, oldest first.
async fn statement_drafts(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    owner: Option<&str>,
) -> Result<Vec<StatementDraftView>, AppError> {
    let household_id = ctx.household_id.to_string();
    let rows = sqlx::query_as!(
        StatementDraftView,
        r#"SELECT i.id AS "id!", i.account_id, a.name AS account_name, i.filename, i.created_at,
                  (SELECT count(*) FROM statement_lines l WHERE l.import_id = i.id) AS "line_count!: i64"
           FROM statement_imports i
           JOIN accounts a ON a.id = i.account_id AND a.household_id = i.household_id
           WHERE i.household_id = ?1 AND i.status = 'draft'
             AND (?2 IS NULL OR a.owner_user_id = ?2)
           ORDER BY i.created_at, i.id LIMIT ?3"#,
        household_id,
        owner,
        MAX_ROWS,
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows)
}

/// Active asset and liability accounts reconciled before, but not within
/// [`STALE_RECONCILIATION_DAYS`]; the longest-waiting first.
async fn stale_reconciliations(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    owner: Option<&str>,
    today: NaiveDate,
) -> Result<Vec<StaleReconciliationView>, AppError> {
    let household_id = ctx.household_id.to_string();
    let cutoff = days_before(today, STALE_RECONCILIATION_DAYS)?.to_string();
    let rows = sqlx::query!(
        r#"SELECT a.id AS "id!", a.name AS "name!", max(r.statement_date) AS "last!: String"
           FROM accounts a
           JOIN reconciliations r ON r.account_id = a.id AND r.household_id = a.household_id
           WHERE a.household_id = ?1 AND a.active = 1 AND a.type IN ('asset', 'liability')
             AND (?2 IS NULL OR a.owner_user_id = ?2)
           GROUP BY a.id, a.name
           HAVING max(r.statement_date) < ?3
           ORDER BY max(r.statement_date), a.name LIMIT ?4"#,
        household_id,
        owner,
        cutoff,
        MAX_ROWS,
    )
    .fetch_all(&mut *conn)
    .await?;
    rows.into_iter()
        .map(|row| {
            let last: NaiveDate = parse_stored(&row.last)?;
            Ok(StaleReconciliationView {
                days_since: (today - last).num_days(),
                account_id: row.id,
                account_name: row.name,
                last_statement_date: row.last,
            })
        })
        .collect()
}
