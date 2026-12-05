#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

//! "Needs attention" (Phase 14). The test clock reads 2026-11-13, so the
//! uncategorised window starts on 2026-08-15 and an account is stale when
//! its last statement is before 2026-09-29.

mod common;

use chrono::NaiveDate;
use common::*;
use saldo_app::accounts::AccountView;
use saldo_app::bills::NewBill;
use saldo_app::categories::NewCategory;
use saldo_app::ctx::{HouseholdCtx, Origin};
use saldo_app::reconciliations::NewReconciliation;
use saldo_app::scope::Scope;

fn day(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

async fn withdrawal(
    test: &TestApp,
    ctx: &HouseholdCtx,
    on: &str,
    from: &AccountView,
    to: &AccountView,
    category: Option<&str>,
) {
    let mut input = split(1, from, to, "10");
    input.date = day(on);
    input.category_id = category.map(|c| c.parse().unwrap());
    test.app
        .transactions
        .create(ctx, Origin::Api, group(vec![input]))
        .await
        .unwrap();
}

async fn reconcile(test: &TestApp, ctx: &HouseholdCtx, account: &AccountView, on: &str) {
    test.app
        .reconciliations
        .create(
            ctx,
            Origin::Api,
            account_id(account),
            NewReconciliation {
                statement_date: day(on),
                statement_balance: "0".into(),
                split_ids: Vec::new(),
                book_difference: false,
            },
        )
        .await
        .unwrap();
}

async fn draft(test: &TestApp, ctx: &HouseholdCtx, account: &AccountView, id: &str) {
    sqlx::query(
        "INSERT INTO statement_imports (id, household_id, account_id, filename, sha256, status,
             currency_code, created_at)
         VALUES (?, ?, ?, 'march.csv', 'abc', 'draft', 'EUR', '2026-11-10T09:00:00.000Z')",
    )
    .bind(id)
    .bind(ctx.household_id.to_string())
    .bind(&account.id)
    .execute(&test.app.pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn an_empty_household_needs_nothing() {
    let (test, setup) = with_household().await;

    let view = test
        .app
        .attention
        .summary(&setup.ctx, Scope::Household)
        .await
        .unwrap();

    assert_eq!(view.total, 0);
    assert_eq!(view.uncategorised.count, 0);
    assert_eq!(view.uncategorised.from, "2026-08-15");
    assert_eq!(view.uncategorised.to, "2026-11-13");
    assert!(view.overdue_bills.is_empty());
    assert!(view.bills_due_this_month.is_empty());
    assert!(view.statement_drafts.is_empty());
    assert!(view.stale_reconciliations.is_empty());
}

#[tokio::test]
async fn counts_recent_uncategorised_withdrawals_and_deposits() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let checking = account(&test, &ctx, "Checking", "asset", None).await;
    let savings = account(&test, &ctx, "Savings", "asset", None).await;
    let food = account(&test, &ctx, "Food", "expense", None).await;
    let category = test
        .app
        .categories
        .create(
            &ctx,
            Origin::Api,
            NewCategory {
                name: "Groceries".into(),
                notes: None,
                color: None,
            },
        )
        .await
        .unwrap();

    withdrawal(&test, &ctx, "2026-11-10", &checking, &food, None).await;
    withdrawal(&test, &ctx, "2026-08-15", &checking, &food, None).await;
    // Not counted: too old, in the future, categorised, or a transfer.
    withdrawal(&test, &ctx, "2026-08-14", &checking, &food, None).await;
    withdrawal(&test, &ctx, "2026-11-20", &checking, &food, None).await;
    withdrawal(
        &test,
        &ctx,
        "2026-11-11",
        &checking,
        &food,
        Some(&category.id),
    )
    .await;
    withdrawal(&test, &ctx, "2026-11-12", &checking, &savings, None).await;

    let view = test
        .app
        .attention
        .summary(&ctx, Scope::Household)
        .await
        .unwrap();

    assert_eq!(view.uncategorised.count, 2);
    assert_eq!(view.total, 2);
}

#[tokio::test]
async fn lists_overdue_bill_periods_oldest_first() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let bill = NewBill {
        name: "Rent".into(),
        amount_min: "800".into(),
        amount_max: "850.5".into(),
        currency: None,
        first_due_date: day("2026-10-01"),
        end_date: None,
        repeat_freq: "monthly".into(),
        skip: None,
        remind_days_before: None,
        remind_every_days: None,
        active: None,
        sort_order: None,
        notes: None,
    };
    test.app
        .bills
        .create(&ctx, Origin::Api, bill)
        .await
        .unwrap();

    let view = test
        .app
        .attention
        .summary(&ctx, Scope::Household)
        .await
        .unwrap();

    let dates: Vec<_> = view.overdue_bills.iter().map(|b| &*b.due_date).collect();
    assert_eq!(dates, ["2026-10-01", "2026-11-01"], "December is not due");
    let first = &view.overdue_bills[0];
    assert_eq!(first.name, "Rent");
    assert_eq!(
        (&*first.amount_min, &*first.amount_max, &*first.currency),
        ("800.00", "850.50", "EUR")
    );
    assert_eq!(view.total, 2);
}

#[tokio::test]
async fn lists_bills_due_later_this_month_without_counting_them() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    for (name, first) in [
        ("Internet", "2026-11-13"),
        ("Phone", "2026-11-28"),
        ("Gas", "2026-11-05"),
    ] {
        let bill = NewBill {
            name: name.into(),
            amount_min: "30".into(),
            amount_max: "30".into(),
            currency: None,
            first_due_date: day(first),
            end_date: None,
            repeat_freq: "monthly".into(),
            skip: None,
            remind_days_before: None,
            remind_every_days: None,
            active: None,
            sort_order: None,
            notes: None,
        };
        test.app
            .bills
            .create(&ctx, Origin::Api, bill)
            .await
            .unwrap();
    }

    let view = test
        .app
        .attention
        .summary(&ctx, Scope::Household)
        .await
        .unwrap();

    let due: Vec<_> = view
        .bills_due_this_month
        .iter()
        .map(|b| (&*b.name, &*b.due_date))
        .collect();
    assert_eq!(
        due,
        [("Internet", "2026-11-13"), ("Phone", "2026-11-28")],
        "today included, overdue and December left out"
    );
    assert_eq!(view.overdue_bills.len(), 1);
    assert_eq!(view.total, 1, "bills not due yet need no decision");
}

#[tokio::test]
async fn lists_drafts_and_stale_reconciliations() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let checking = account(&test, &ctx, "Checking", "asset", None).await;
    let card = account(&test, &ctx, "Card", "asset", None).await;
    let fresh = account(&test, &ctx, "Fresh", "asset", None).await;
    account(&test, &ctx, "Never reconciled", "asset", None).await;
    reconcile(&test, &ctx, &checking, "2026-08-31").await;
    reconcile(&test, &ctx, &checking, "2026-09-28").await;
    reconcile(&test, &ctx, &card, "2026-07-01").await;
    reconcile(&test, &ctx, &fresh, "2026-09-29").await;
    draft(
        &test,
        &ctx,
        &checking,
        "0190f5c3-7a2b-7c00-8000-0000000000d1",
    )
    .await;

    let view = test
        .app
        .attention
        .summary(&ctx, Scope::Household)
        .await
        .unwrap();

    let stale: Vec<_> = view
        .stale_reconciliations
        .iter()
        .map(|s| (&*s.account_name, &*s.last_statement_date, s.days_since))
        .collect();
    assert_eq!(
        stale,
        [("Card", "2026-07-01", 135), ("Checking", "2026-09-28", 46)]
    );
    assert_eq!(view.statement_drafts.len(), 1);
    let draft = &view.statement_drafts[0];
    assert_eq!(
        (&*draft.account_name, &*draft.filename, draft.line_count),
        ("Checking", "march.csv", 0)
    );
    assert_eq!(view.total, 3);
}

#[tokio::test]
async fn the_scope_filters_accounts_but_not_bills() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let member = add_member(&test, &ctx, "member@example.com").await;
    let checking = account(&test, &ctx, "Checking", "asset", None).await;
    reconcile(&test, &ctx, &checking, "2026-07-01").await;
    draft(
        &test,
        &ctx,
        &checking,
        "0190f5c3-7a2b-7c00-8000-0000000000d2",
    )
    .await;

    let everyone = test
        .app
        .attention
        .summary(&ctx, Scope::Household)
        .await
        .unwrap();
    let theirs = test
        .app
        .attention
        .summary(&ctx, Scope::User(member.user_id))
        .await
        .unwrap();

    assert_eq!(everyone.total, 2);
    assert_eq!(theirs.total, 0, "the joint account is not the member's");
}

#[tokio::test]
async fn another_household_sees_none_of_it() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let checking = account(&test, &ctx, "Checking", "asset", None).await;
    let food = account(&test, &ctx, "Food", "expense", None).await;
    withdrawal(&test, &ctx, "2026-11-10", &checking, &food, None).await;
    reconcile(&test, &ctx, &checking, "2026-07-01").await;
    draft(
        &test,
        &ctx,
        &checking,
        "0190f5c3-7a2b-7c00-8000-0000000000d3",
    )
    .await;
    let other = other_household(&test).await;
    sqlx::query("UPDATE households SET timezone = 'UTC' WHERE id = ?")
        .bind(other.household_id.to_string())
        .execute(&test.app.pool)
        .await
        .unwrap();

    let view = test
        .app
        .attention
        .summary(&other, Scope::Household)
        .await
        .unwrap();

    assert_eq!(view.total, 0);
}
