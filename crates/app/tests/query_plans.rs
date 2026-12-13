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

/// The first page walks groups in list order and stops after a page: no
/// sort of the whole ledger, and a `from` date narrows the walk.
#[tokio::test]
async fn transaction_list_walks_groups_in_list_order() {
    let plan = plan(
        "EXPLAIN QUERY PLAN SELECT g.id FROM transaction_groups g
         WHERE g.household_id = ?1 AND g.sort_date >= coalesce(?2, '')
           AND EXISTS (SELECT 1 FROM splits s WHERE s.household_id = g.household_id
                       AND s.group_id = g.id AND (?2 IS NULL OR s.date >= ?2))
         ORDER BY g.sort_date DESC, g.id DESC LIMIT ?3",
    )
    .await;
    assert!(
        plan.contains("transaction_groups_sort (household_id=? AND sort_date>?)"),
        "{plan}"
    );
    assert!(!plan.contains("TEMP B-TREE"), "{plan}");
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

#[tokio::test]
async fn capture_finds_a_description_by_its_index() {
    let plan = plan(
        "EXPLAIN QUERY PLAN SELECT s.id FROM splits s
         JOIN accounts a ON a.id = (CASE WHEN s.kind = 'deposit' THEN s.source_account_id
                                         ELSE s.destination_account_id END)
         WHERE s.household_id = ?1 AND s.description = ?2 COLLATE NOCASE AND s.kind = ?3
           AND a.active = 1 AND a.type = ?4
         ORDER BY (CASE WHEN s.kind = 'deposit' THEN s.destination_account_id
                        ELSE s.source_account_id END) IS ?5 DESC,
                  +s.date DESC, s.created_at DESC, s.id DESC
         LIMIT 1",
    )
    .await;
    assert!(
        plan.contains("splits_description (household_id=? AND description=?)"),
        "{plan}"
    );
}

#[tokio::test]
async fn capture_finds_a_payment_between_two_accounts_by_index() {
    let plan = plan(
        "EXPLAIN QUERY PLAN SELECT id FROM splits
         WHERE +household_id = ?1 AND kind = ?2 AND source_account_id = ?3
           AND destination_account_id = ?4
         ORDER BY date DESC, created_at DESC, id DESC LIMIT 1",
    )
    .await;
    assert!(
        plan.contains("splits_source_date (source_account_id=?)")
            || plan.contains("splits_destination_date (destination_account_id=?)"),
        "{plan}"
    );
}
