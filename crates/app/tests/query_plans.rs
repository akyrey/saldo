#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

//! The hot queries on `splits` must use the indexes made for them. Without
//! table statistics SQLite easily prefers an index on `household_id` alone,
//! which reads every split of the household: seconds on a networked disk.
//! The statements are the index-relevant core of the real ones.

use saldo_app::db;

/// SQLite's plan for `sql`, one step per line (like MySQL's `EXPLAIN`).
async fn plan(sql: &'static str) -> String {
    let pool = db::connect_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let steps: Vec<(i64, i64, i64, String)> = sqlx::query_as(sql).fetch_all(&pool).await.unwrap();
    steps
        .into_iter()
        .map(|(_, _, _, detail)| detail)
        .collect::<Vec<_>>()
        .join("\n")
}

#[tokio::test]
async fn splits_of_a_page_of_groups_are_found_by_group() {
    let plan = plan(
        "EXPLAIN QUERY PLAN SELECT id, description FROM splits
         WHERE household_id = ? AND group_id IN (SELECT value FROM json_each(?))
         ORDER BY group_id, position",
    )
    .await;
    assert!(
        plan.contains("splits_household_group (household_id=? AND group_id=?)"),
        "{plan}"
    );
}

#[tokio::test]
async fn transaction_list_sorts_by_date_from_the_index_alone() {
    let plan = plan(
        "EXPLAIN QUERY PLAN SELECT g.id FROM transaction_groups g WHERE g.household_id = ?1
         ORDER BY (SELECT max(s2.date) FROM splits s2
                   WHERE s2.household_id = g.household_id AND s2.group_id = g.id) DESC, g.id DESC",
    )
    .await;
    assert!(
        plan.contains("s2 USING COVERING INDEX splits_household_group"),
        "{plan}"
    );
}

#[tokio::test]
async fn balances_are_summed_from_the_index_alone() {
    let plan = plan(
        "EXPLAIN QUERY PLAN SELECT a.currency_code,
                SUM(CASE WHEN s.destination_account_id = a.id THEN 1 ELSE -1 END
                    * CASE WHEN s.foreign_currency_code = a.currency_code
                           THEN s.foreign_amount_minor ELSE s.amount_minor END)
         FROM splits s
         JOIN accounts a ON a.household_id = s.household_id
                        AND a.id IN (s.source_account_id, s.destination_account_id)
         WHERE s.household_id = ?1 AND s.date <= ?3
           AND a.id IN (SELECT value FROM json_each(?2))
         GROUP BY a.currency_code",
    )
    .await;
    assert!(
        plan.contains("s USING COVERING INDEX splits_balance"),
        "{plan}"
    );
}

#[tokio::test]
async fn budget_spending_is_read_from_the_index_alone() {
    let plan = plan(
        "EXPLAIN QUERY PLAN
         SELECT date, amount_minor, currency_code, foreign_amount_minor, foreign_currency_code
         FROM splits
         WHERE household_id = ? AND budget_id = ? AND kind = 'withdrawal' AND date >= ? AND date <= ?",
    )
    .await;
    assert!(
        plan.contains("COVERING INDEX splits_budget_spend"),
        "{plan}"
    );
}
