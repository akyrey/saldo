//! "Safe to spend this month" against a hand-computed household. Today is
//! Friday 2026-11-13: 18 days are left in November, today included.

#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

mod common;

use chrono::NaiveDate;
use common::*;
use saldo_app::accounts::NewAccount;
use saldo_app::bills::NewBill;
use saldo_app::budgets::{NewBudget, NewBudgetLimit};
use saldo_app::ctx::Origin;
use saldo_app::piggy_banks::NewPiggyBank;
use saldo_app::scope::Scope;

#[tokio::test]
async fn safe_to_spend_adds_income_and_subtracts_every_commitment() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let app = &test.app;
    let checking = account(&test, &ctx, "Checking", "asset", None).await;
    let savings = app
        .accounts
        .create(
            &ctx,
            Origin::Api,
            NewAccount {
                name: "Savings".into(),
                account_type: "asset".into(),
                asset_role: Some("savings".into()),
                ..NewAccount::default()
            },
        )
        .await
        .unwrap();
    let salary = account(&test, &ctx, "Salary", "revenue", None).await;
    let shop = account(&test, &ctx, "Shop", "expense", None).await;
    let budget = app
        .budgets
        .create(
            &ctx,
            Origin::Api,
            NewBudget {
                name: "Groceries".into(),
                ..NewBudget::default()
            },
        )
        .await
        .unwrap();
    let limit = NewBudgetLimit {
        start_date: date(1),
        end_date: date(30),
        amount: "500".into(),
        currency: None,
        notes: None,
    };
    app.budgets
        .create_limit(&ctx, Origin::Api, budget.id.parse().unwrap(), limit)
        .await
        .unwrap();

    let mut shopping = split(5, &checking, &shop, "300");
    shopping.budget_id = Some(budget.id.parse().unwrap());
    for input in [
        split(1, &salary, &checking, "2000"),
        shopping,
        // Dated later this month: planned.
        split(20, &checking, &shop, "50"),
        split(25, &salary, &checking, "100"),
        split(28, &checking, &savings, "150"),
    ] {
        app.transactions
            .create(&ctx, Origin::Api, group(vec![input]))
            .await
            .unwrap();
    }
    app.bills
        .create(
            &ctx,
            Origin::Api,
            NewBill {
                name: "Internet".into(),
                amount_min: "60".into(),
                amount_max: "80".into(),
                currency: None,
                first_due_date: date(20),
                end_date: None,
                repeat_freq: "monthly".into(),
                skip: None,
                remind_days_before: None,
                remind_every_days: None,
                active: None,
                sort_order: None,
                notes: None,
            },
        )
        .await
        .unwrap();
    app.piggy_banks
        .create(
            &ctx,
            Origin::Api,
            NewPiggyBank {
                name: "Holiday".into(),
                currency: None,
                target_amount: Some("1200".into()),
                start_date: None,
                target_date: NaiveDate::from_ymd_opt(2027, 2, 28),
                active: None,
                sort_order: None,
                notes: None,
                account_ids: vec![account_id(&savings)],
            },
        )
        .await
        .unwrap();

    let view = app
        .safe_to_spend
        .current(&ctx, Scope::Household)
        .await
        .unwrap();
    let p = &view.parts;
    assert_eq!(
        (view.from.as_str(), view.to.as_str()),
        ("2026-11-01", "2026-11-30")
    );
    assert_eq!(p.income_received, "2000.00");
    assert_eq!(p.income_planned, "100.00");
    assert_eq!(p.spent, "300.00");
    assert_eq!(p.bills, "80.00", "at the highest amount");
    assert_eq!(p.planned, "50.00");
    // 1200 over November to February.
    assert_eq!(p.piggy_banks, "300.00");
    assert_eq!(p.savings_transfers, "150.00");
    // 2100 - (300 + 80 + 50 + 300 + 150) = 1220: the 200 left in the
    // groceries budget is not set aside.
    assert_eq!(view.safe_to_spend, "1220.00");
    assert_eq!(view.days_left, 18);
    assert_eq!(view.per_day, "67.77");
    let parts: Vec<_> = view.items.iter().map(|i| i.part.as_str()).collect();
    for part in [
        "income_planned",
        "bills",
        "planned",
        "piggy_banks",
        "savings_transfers",
    ] {
        assert!(parts.contains(&part), "{part} is listed");
    }
    assert!(!parts.contains(&"budgets"));
}

#[tokio::test]
async fn an_empty_household_has_nothing_to_spend() {
    let (test, setup) = with_household().await;
    let view = test
        .app
        .safe_to_spend
        .current(&setup.ctx, Scope::Household)
        .await
        .unwrap();
    assert_eq!(view.safe_to_spend, "0.00");
    assert_eq!(view.currency, "EUR");
    assert!(view.items.is_empty());
}

/// A withdrawal of `amount` from `from` to `to` on `on`.
async fn pay(
    test: &common::TestApp,
    ctx: &saldo_app::ctx::HouseholdCtx,
    from: &saldo_app::accounts::AccountView,
    to: &saldo_app::accounts::AccountView,
    on: NaiveDate,
    amount: &str,
) {
    let mut input = split(1, from, to, amount);
    input.date = on;
    test.app
        .transactions
        .create(ctx, Origin::Api, group(vec![input]))
        .await
        .unwrap();
}

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

#[tokio::test]
async fn repeating_payments_still_to_come_are_likely() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let app = &test.app;
    let checking = account(&test, &ctx, "Checking", "asset", None).await;
    let streaming = account(&test, &ctx, "Streaming", "expense", None).await;
    let bakery = account(&test, &ctx, "Bakery", "expense", None).await;
    let gym = account(&test, &ctx, "Gym", "expense", None).await;
    let landlord = account(&test, &ctx, "Landlord", "expense", None).await;
    for m in [8, 9, 10] {
        // Monthly on the 20th: due again on 20 November.
        pay(
            &test,
            &ctx,
            &checking,
            &streaming,
            day(2026, m, 20),
            "12.99",
        )
        .await;
        // The gym is already entered for 25 November: planned, not likely.
        pay(&test, &ctx, &checking, &gym, day(2026, m, 25), "30").await;
        // Rent has a recurrence: planned, not likely.
        pay(&test, &ctx, &checking, &landlord, day(2026, m, 10), "800").await;
    }
    pay(&test, &ctx, &checking, &gym, day(2026, 11, 25), "30").await;
    // Weekly on Fridays: today (the 13th), the 20th and the 27th.
    for d in [16, 23, 30] {
        pay(&test, &ctx, &checking, &bakery, day(2026, 10, d), "5").await;
    }
    pay(&test, &ctx, &checking, &bakery, day(2026, 11, 6), "5").await;
    app.recurrences
        .create(&ctx, Origin::Api, rent_recurrence(&checking, &landlord))
        .await
        .unwrap();

    let view = app
        .safe_to_spend
        .current(&ctx, Scope::Household)
        .await
        .unwrap();

    assert_eq!(view.parts.likely, "27.99");
    let likely: Vec<_> = view
        .items
        .iter()
        .filter(|i| i.part == "likely")
        .map(|i| (i.title.as_str(), i.date.as_deref(), i.amount.as_str()))
        .collect();
    assert_eq!(
        likely,
        vec![
            ("Bakery", Some("2026-11-13"), "5.00"),
            ("Bakery", Some("2026-11-20"), "5.00"),
            ("Streaming", Some("2026-11-20"), "12.99"),
            ("Bakery", Some("2026-11-27"), "5.00"),
        ]
    );
    assert!(
        view.items
            .iter()
            .all(|i| i.part != "likely" || i.source == "subscription")
    );
}

fn rent_recurrence(
    from: &saldo_app::accounts::AccountView,
    to: &saldo_app::accounts::AccountView,
) -> saldo_app::recurrences::RecurrenceInput {
    use saldo_app::recurrences::{RecurrenceInput, RepetitionInput, TemplateSplitInput};
    RecurrenceInput {
        title: "Rent".to_string(),
        description: None,
        first_date: day(2026, 12, 10),
        repeat_until: None,
        max_occurrences: None,
        apply_rules: None,
        active: None,
        notes: None,
        repetitions: vec![RepetitionInput {
            kind: "monthly".to_string(),
            moment: "10".to_string(),
            skip: 0,
            weekend_policy: None,
        }],
        splits: vec![TemplateSplitInput {
            description: "Rent".to_string(),
            source_id: account_id(from),
            destination_id: account_id(to),
            amount: "800".to_string(),
            currency: None,
            foreign_amount: None,
            foreign_currency: None,
            category_id: None,
            budget_id: None,
            bill_id: None,
            piggy_bank_id: None,
            tag_ids: Vec::new(),
        }],
    }
}

async fn category(
    test: &common::TestApp,
    ctx: &saldo_app::ctx::HouseholdCtx,
    name: &str,
) -> String {
    test.app
        .categories
        .create(
            ctx,
            Origin::Api,
            saldo_app::categories::NewCategory {
                name: name.into(),
                notes: None,
                color: None,
            },
        )
        .await
        .unwrap()
        .id
}

#[tokio::test]
async fn usual_spending_per_category_is_still_to_come() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let app = &test.app;
    let checking = account(&test, &ctx, "Checking", "asset", None).await;
    let shop = account(&test, &ctx, "Shop", "expense", None).await;
    let misc = account(&test, &ctx, "Misc", "expense", None).await;
    let streaming = account(&test, &ctx, "Streaming", "expense", None).await;
    let groceries = category(&test, &ctx, "Groceries").await;
    let fun = category(&test, &ctx, "Fun").await;
    let take_away = category(&test, &ctx, "Take away").await;
    let budget = app
        .budgets
        .create(
            &ctx,
            Origin::Api,
            NewBudget {
                name: "Take away".into(),
                ..NewBudget::default()
            },
        )
        .await
        .unwrap();
    let limit = NewBudgetLimit {
        start_date: date(1),
        end_date: date(30),
        amount: "100".into(),
        currency: None,
        notes: None,
    };
    app.budgets
        .create_limit(&ctx, Origin::Api, budget.id.parse().unwrap(), limit)
        .await
        .unwrap();
    let book = |to: &saldo_app::accounts::AccountView,
                on: NaiveDate,
                amount: &str,
                cat: Option<&str>,
                budget_id: Option<&str>| {
        let mut input = split(1, &checking, to, amount);
        input.date = on;
        input.category_id = cat.map(|c| c.parse().unwrap());
        input.budget_id = budget_id.map(|b| b.parse().unwrap());
        app.transactions
            .create(&ctx, Origin::Api, group(vec![input]))
    };
    for m in [8, 9, 10] {
        // Groceries: 400 in each of the last three months.
        book(&shop, day(2026, m, 3), "400", Some(&groceries), None)
            .await
            .unwrap();
        // Under a budget with a limit this month: usual like any other.
        book(
            &shop,
            day(2026, m, 8),
            "50",
            Some(&take_away),
            Some(&budget.id),
        )
        .await
        .unwrap();
        // A repeating payment counts as likely, not usual.
        book(&streaming, day(2026, m, 20), "12.99", Some(&fun), None)
            .await
            .unwrap();
    }
    // Uncategorised: 20 in September, a one-off 60 in October.
    book(&misc, day(2026, 9, 10), "20", None, None)
        .await
        .unwrap();
    book(&misc, day(2026, 10, 10), "60", None, None)
        .await
        .unwrap();
    // This month so far.
    book(&shop, day(2026, 11, 5), "100", Some(&groceries), None)
        .await
        .unwrap();
    // A recurrence's own transactions are planned, not usual.
    let rent = app
        .recurrences
        .create(
            &ctx,
            Origin::Api,
            groceries_recurrence(&checking, &shop, &groceries),
        )
        .await
        .unwrap();
    app.recurrences
        .fire(
            &ctx,
            Origin::Api,
            rent.id.parse().unwrap(),
            day(2026, 10, 15),
        )
        .await
        .unwrap();

    let view = app
        .safe_to_spend
        .current(&ctx, Scope::Household)
        .await
        .unwrap();

    // Groceries: usual 400 (the median of the last three months), 100
    // spent, 18 of 30 days left: 300 by amount beats 240 by pace.
    // Uncategorised: usual 20 (the median of 0, 20 and 60: the one-off 60
    // does not lift it), 20 by amount beats 12 by pace.
    let usual: Vec<_> = view
        .items
        .iter()
        .filter(|i| i.part == "usual")
        .map(|i| (i.title.as_str(), i.source.as_str(), i.amount.as_str()))
        .collect();
    assert_eq!(
        usual,
        vec![
            ("Groceries", "category", "300.00"),
            ("Take away", "category", "50.00"),
            ("Uncategorised", "category", "20.00")
        ]
    );
    assert_eq!(view.parts.usual, "370.00");
    assert!(view.usual_included);

    // Left out of the figure on request, still listed.
    let without = app
        .safe_to_spend
        .current_with(&ctx, Scope::Household, false)
        .await
        .unwrap();
    assert!(!without.usual_included);
    assert_eq!(without.parts.usual, "370.00");
    // In minor units: "-582.99" -> -58299.
    let minor = |v: &saldo_app::safe_to_spend::SafeToSpendView| -> i64 {
        v.safe_to_spend.replace('.', "").parse().unwrap()
    };
    assert_eq!(minor(&without) - minor(&view), 37_000);
}

fn groceries_recurrence(
    from: &saldo_app::accounts::AccountView,
    to: &saldo_app::accounts::AccountView,
    category: &str,
) -> saldo_app::recurrences::RecurrenceInput {
    let mut input = rent_recurrence(from, to);
    input.first_date = day(2026, 12, 15);
    input.repetitions[0].moment = "15".to_string();
    input.splits[0].category_id = Some(category.parse().unwrap());
    input.active = Some(false);
    input
}

/// A recurrence monthly on the `moment`th, paid by hand today (the 13th):
/// the payment is spent and must not be planned as well.
async fn assert_paid_by_hand_counts_once(moment: &str, fire_on: NaiveDate, scheduler_ran: bool) {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let checking = account(&test, &ctx, "Checking", "asset", None).await;
    let landlord = account(&test, &ctx, "Landlord", "expense", None).await;
    let mut input = rent_recurrence(&checking, &landlord);
    input.first_date = date(1);
    input.repetitions[0].moment = moment.to_string();
    let service = &test.app.recurrences;
    let rent = service.create(&ctx, Origin::Api, input).await.unwrap();
    if scheduler_ran {
        service.fire_due(&ctx).await.unwrap();
    }

    service
        .fire_early(&ctx, Origin::Api, rent.id.parse().unwrap(), fire_on)
        .await
        .unwrap();

    let view = test
        .app
        .safe_to_spend
        .current(&ctx, Scope::Household)
        .await
        .unwrap();
    assert_eq!(view.safe_to_spend, "-800.00");
}

#[tokio::test]
async fn a_recurrence_paid_early_by_hand_counts_once() {
    assert_paid_by_hand_counts_once("14", date(13), true).await;
    assert_paid_by_hand_counts_once("14", date(13), false).await;
}

#[tokio::test]
async fn a_recurrence_paid_by_hand_on_its_date_counts_once() {
    // Today, before the scheduler got to it; and created ahead for the 20th.
    assert_paid_by_hand_counts_once("13", date(13), false).await;
    assert_paid_by_hand_counts_once("20", date(20), true).await;
}
