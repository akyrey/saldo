//! "Usual spending still to come": what each category usually costs per
//! month (`saldo_core::safe_to_spend::usual_monthly`) and is still to come
//! this month (`still_to_come`). Spending another part already counts is
//! left out, so nothing is counted twice: bills, recurrences, repeating
//! payees (likely payments) and budgets with a limit this month.

use std::collections::BTreeMap;

use chrono::{Datelike, Months, NaiveDate};
use saldo_core::safe_to_spend::{still_to_come, usual_monthly};
use sqlx::SqlitePool;

use super::{Item, Month};
use crate::ctx::HouseholdCtx;
use crate::db::json_list;
use crate::error::AppError;
use crate::scope::Scope;

/// How many complete months before this one the long average covers.
pub const HISTORY_MONTHS: u32 = 12;
/// The title of the uncategorised bucket.
const UNCATEGORISED: &str = "Uncategorised";

/// Spending of one category (`None`: uncategorised): one total per month,
/// the complete months oldest first, then this month so far.
struct Category {
    name: String,
    months: Vec<i64>,
}

/// One item per category with something still to come, sorted by name with
/// the uncategorised bucket last.
pub(super) async fn spending(
    pool: &SqlitePool,
    ctx: &HouseholdCtx,
    scope: Scope,
    month: Month,
    code: &str,
    repeating_payees: &[String],
) -> Result<Vec<Item>, AppError> {
    let starts = month_starts(month.start)?;
    let categories =
        monthly_totals(pool, ctx, scope, month, code, repeating_payees, &starts).await?;
    let days_left = (month.end - month.today).num_days() + 1;
    let days_in_month = i64::from(month.end.day());
    let mut items = Vec::new();
    for (id, category) in categories {
        let Some((spent, complete)) = category.months.split_last() else {
            continue;
        };
        let amount = still_to_come(usual_monthly(complete), *spent, days_left, days_in_month);
        if amount > 0 {
            items.push(Item {
                part: "usual",
                source: "category".to_string(),
                source_id: id.unwrap_or_default(),
                title: category.name,
                date: None,
                amount,
            });
        }
    }
    items.sort_by(|a, b| {
        (a.source_id.is_empty(), &a.title).cmp(&(b.source_id.is_empty(), &b.title))
    });
    Ok(items)
}

/// The first day of each of the [`HISTORY_MONTHS`] months before `start`,
/// oldest first, then `start` itself.
fn month_starts(start: NaiveDate) -> Result<Vec<NaiveDate>, AppError> {
    (0..=HISTORY_MONTHS)
        .rev()
        .map(|back| {
            start
                .checked_sub_months(Months::new(back))
                .ok_or_else(|| AppError::Internal("date out of range".to_string()))
        })
        .collect()
}

/// Per category, the totals of the months in `starts` (a month without
/// spending is zero), counting only variable spending up to today.
async fn monthly_totals(
    pool: &SqlitePool,
    ctx: &HouseholdCtx,
    scope: Scope,
    month: Month,
    code: &str,
    repeating_payees: &[String],
    starts: &[NaiveDate],
) -> Result<BTreeMap<Option<String>, Category>, AppError> {
    let household_id = ctx.household_id.to_string();
    let owner = scope.owner(ctx);
    let from = starts.first().copied().unwrap_or(month.start).to_string();
    let (today, start, end) = (
        month.today.to_string(),
        month.start.to_string(),
        month.end.to_string(),
    );
    let payees = json_list(repeating_payees)?;
    let rows = sqlx::query!(
        r#"SELECT s.category_id, c.name AS "category_name?",
                  substr(s.date, 1, 7) AS "month!: String",
                  SUM(s.amount_minor) AS "total!: i64"
           FROM splits s
           JOIN transaction_groups g ON g.household_id = s.household_id AND g.id = s.group_id
           JOIN accounts src ON src.household_id = s.household_id AND src.id = s.source_account_id
           LEFT JOIN categories c ON c.household_id = s.household_id AND c.id = s.category_id
           WHERE s.household_id = ?1 AND s.kind = 'withdrawal' AND s.currency_code = ?2
             AND s.date >= ?3 AND s.date <= ?4
             AND (?5 IS NULL OR src.owner_user_id = ?5)
             AND s.bill_id IS NULL AND g.recurrence_id IS NULL
             AND s.destination_account_id NOT IN (SELECT value FROM json_each(?6))
             AND NOT EXISTS (SELECT 1 FROM budget_limits l
                             WHERE l.household_id = s.household_id AND l.budget_id = s.budget_id
                               AND l.start_date <= ?8 AND l.end_date >= ?7)
           GROUP BY s.category_id, c.name, substr(s.date, 1, 7)"#,
        household_id,
        code,
        from,
        today,
        owner,
        payees,
        start,
        end,
    )
    .fetch_all(pool)
    .await?;
    let keys: Vec<String> = starts
        .iter()
        .map(|d| d.format("%Y-%m").to_string())
        .collect();
    let mut categories: BTreeMap<Option<String>, Category> = BTreeMap::new();
    for row in rows {
        let Some(slot) = keys.iter().position(|k| *k == row.month) else {
            continue;
        };
        let name = row
            .category_name
            .unwrap_or_else(|| UNCATEGORISED.to_string());
        let category = categories
            .entry(row.category_id)
            .or_insert_with(|| Category {
                name,
                months: vec![0; keys.len()],
            });
        category.months[slot] += row.total;
    }
    Ok(categories)
}
