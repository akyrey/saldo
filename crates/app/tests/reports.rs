#![allow(clippy::unwrap_used)] // test helpers outside #[test] functions

mod common;

use chrono::{Datelike, NaiveDate};
use common::*;
use saldo_app::accounts::{AccountView, NewAccount};
use saldo_app::budgets::{NewBudget, NewBudgetLimit};
use saldo_app::categories::NewCategory;
use saldo_app::ctx::{HouseholdCtx, Origin};
use saldo_app::error::AppError;
use saldo_app::reports::{Interval, ReportFilter, ReportQuery};
use saldo_app::scope::Scope;
use saldo_app::tags::NewTag;
use saldo_app::transactions::SplitInput;
use saldo_core::{AccountId, BudgetId, CategoryId, TagId, UserId};

fn day(m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, d).unwrap()
}

fn query(from: NaiveDate, to: NaiveDate, interval: Interval, scope: Scope) -> ReportQuery {
    ReportQuery {
        from,
        to,
        interval,
        scope,
    }
}

/// Minor units as a two-decimal string, the way the reports print EUR and USD.
fn money(minor: i64) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", minor.abs() / 100, minor.abs() % 100)
}

async fn scalar(test: &TestApp, sql: &str) -> i64 {
    let (n,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(sql.to_string()))
        .fetch_one(&test.app.pool)
        .await
        .unwrap();
    n
}

async fn owned(
    test: &TestApp,
    ctx: &HouseholdCtx,
    name: &str,
    account_type: &str,
    currency: Option<&str>,
    owner: Option<UserId>,
) -> AccountView {
    let input = NewAccount {
        name: name.into(),
        account_type: account_type.into(),
        currency: currency.map(str::to_string),
        owner_user_id: owner,
        ..NewAccount::default()
    };
    test.app
        .accounts
        .create(ctx, Origin::Api, input)
        .await
        .unwrap()
}

/// Moves a split built for November to the same day of month `m`.
fn on(mut s: SplitInput, m: u32) -> SplitInput {
    s.date = day(m, s.date.day0() + 1);
    s
}

struct Ledger {
    food: CategoryId,
    trip: TagId,
    budget: BudgetId,
    card: AccountId,
    member: UserId,
}

/// A small household ledger over October to December 2026.
async fn ledger(test: &TestApp, ctx: &HouseholdCtx) -> Ledger {
    let member = add_member(test, ctx, "partner@example.com").await.user_id;
    let checking = owned(test, ctx, "Checking", "asset", None, Some(ctx.user_id)).await;
    let savings = owned(test, ctx, "Savings", "asset", None, Some(ctx.user_id)).await;
    let card = owned(test, ctx, "Card", "liability", None, Some(member)).await;
    let wallet = owned(test, ctx, "Wallet", "asset", Some("USD"), Some(ctx.user_id)).await;
    let groceries = owned(test, ctx, "Groceries", "expense", None, None).await;
    let rent = owned(test, ctx, "Rent", "expense", None, None).await;
    let shop = owned(test, ctx, "US shop", "expense", Some("USD"), None).await;
    let employer = owned(test, ctx, "Employer", "revenue", None, None).await;
    let food = test
        .app
        .categories
        .create(
            ctx,
            Origin::Api,
            NewCategory {
                name: "Food".into(),
                notes: None,
                color: None,
            },
        )
        .await
        .unwrap();
    let food: CategoryId = food.id.parse().unwrap();
    let trip = test
        .app
        .tags
        .create(
            ctx,
            Origin::Api,
            NewTag {
                name: "trip".into(),
                description: None,
            },
        )
        .await
        .unwrap();
    let trip: TagId = trip.id.parse().unwrap();
    let budget = test
        .app
        .budgets
        .create(
            ctx,
            Origin::Api,
            NewBudget {
                name: "Food".into(),
                ..NewBudget::default()
            },
        )
        .await
        .unwrap();
    let budget: BudgetId = budget.id.parse().unwrap();
    test.app
        .budgets
        .create_limit(
            ctx,
            Origin::Api,
            budget,
            NewBudgetLimit {
                start_date: day(11, 1),
                end_date: day(11, 30),
                amount: "300".into(),
                currency: None,
                notes: None,
            },
        )
        .await
        .unwrap();

    let mut shop_split = split(2, &checking, &groceries, "42.50");
    shop_split.category_id = Some(food);
    shop_split.tag_ids = vec![trip];
    shop_split.budget_id = Some(budget);
    let mut card_split = split(3, &card, &groceries, "17.25");
    card_split.category_id = Some(food);
    let mut usd = split(12, &wallet, &shop, "10.00");
    usd.tag_ids = vec![trip];
    for splits in [
        vec![on(split(30, &employer, &checking, "2500.00"), 10)],
        vec![shop_split, card_split],
        vec![split(5, &checking, &savings, "100.00")],
        vec![split(10, &employer, &checking, "2500.00")],
        vec![split(10, &employer, &wallet, "50.00")],
        vec![usd],
        vec![on(split(1, &checking, &rent, "800.00"), 12)],
    ] {
        test.app
            .transactions
            .create(ctx, Origin::Api, group(splits))
            .await
            .unwrap();
    }
    Ledger {
        food,
        trip,
        budget,
        card: account_id(&card),
        member,
    }
}

const NOV: &str = "date >= '2026-11-01' AND date <= '2026-11-30'";

#[tokio::test]
async fn cash_flow_totals_match_an_independent_query() {
    let (test, setup) = with_household().await;
    let ctx = &setup.ctx;
    ledger(&test, ctx).await;

    let report = test
        .app
        .reports
        .cash_flow(
            ctx,
            &query(day(11, 1), day(11, 30), Interval::Month, Scope::Household),
            &ReportFilter::default(),
        )
        .await
        .unwrap();

    let sum = |kind: &str, currency: &str| {
        format!(
            "SELECT COALESCE(SUM(amount_minor), 0) FROM splits WHERE {NOV} AND kind = '{kind}' AND currency_code = '{currency}'"
        )
    };
    let codes: Vec<_> = report
        .currencies
        .iter()
        .map(|c| c.currency.as_str())
        .collect();
    assert_eq!(codes, ["EUR", "USD"], "primary currency first");
    for currency in &report.currencies {
        let income = scalar(&test, &sum("deposit", &currency.currency)).await;
        let expenses = scalar(&test, &sum("withdrawal", &currency.currency)).await;
        assert_eq!(currency.income, money(income));
        assert_eq!(currency.expenses, money(expenses));
        assert_eq!(currency.net, money(income - expenses));
        assert_eq!(currency.intervals.len(), 1);
        assert_eq!(currency.intervals[0].expenses, currency.expenses);
    }
    // The transfer to savings is neither income nor expense.
    assert_eq!(report.currencies[0].income, "2500.00");
    assert_eq!(report.currencies[0].expenses, "59.75");

    let weekly = test
        .app
        .reports
        .cash_flow(
            ctx,
            &query(day(11, 1), day(11, 30), Interval::Week, Scope::Household),
            &ReportFilter::default(),
        )
        .await
        .unwrap();
    let eur = &weekly.currencies[0];
    assert_eq!(eur.intervals.len(), 6);
    assert_eq!(
        (
            eur.intervals[0].start.as_str(),
            eur.intervals[0].end.as_str()
        ),
        ("2026-11-01", "2026-11-01")
    );
    assert_eq!(eur.intervals[1].expenses, "59.75");
    assert_eq!(eur.intervals[2].income, "2500.00");
}

#[tokio::test]
async fn scope_counts_only_the_members_accounts() {
    let (test, setup) = with_household().await;
    let ctx = &setup.ctx;
    let ledger = ledger(&test, ctx).await;
    let mine = test
        .app
        .reports
        .cash_flow(
            ctx,
            &query(
                day(11, 1),
                day(11, 30),
                Interval::Month,
                Scope::User(ledger.member),
            ),
            &ReportFilter::default(),
        )
        .await
        .unwrap();
    assert_eq!(mine.currencies.len(), 1);
    assert_eq!(
        (
            mine.currencies[0].income.as_str(),
            mine.currencies[0].expenses.as_str()
        ),
        ("0.00", "17.25")
    );
}

#[tokio::test]
async fn categories_tags_and_budgets_break_spending_down() {
    let (test, setup) = with_household().await;
    let ctx = &setup.ctx;
    let ledger = ledger(&test, ctx).await;
    let nov = query(day(11, 1), day(11, 30), Interval::Month, Scope::Household);

    let by_category = test
        .app
        .reports
        .by_category(ctx, &nov, &ReportFilter::default())
        .await
        .unwrap();
    let eur = &by_category.currencies[0];
    let food = eur
        .items
        .iter()
        .find(|i| i.id == Some(ledger.food.to_string()))
        .unwrap();
    let expected = scalar(&test, &format!("SELECT SUM(amount_minor) FROM splits WHERE {NOV} AND kind = 'withdrawal' AND category_id = '{}'", ledger.food)).await;
    assert_eq!(
        (food.name.as_deref(), food.expenses.clone()),
        (Some("Food"), money(expected))
    );
    let none = eur.items.iter().find(|i| i.id.is_none()).unwrap();
    assert_eq!(none.income, "2500.00");
    assert_eq!(eur.items[0].expenses, "59.75", "largest expenses first");

    let by_tag = test
        .app
        .reports
        .by_tag(ctx, &nov, &ReportFilter::default())
        .await
        .unwrap();
    let tagged: Vec<_> = by_tag
        .currencies
        .iter()
        .map(|c| {
            (
                c.currency.as_str(),
                c.items
                    .iter()
                    .find(|i| i.name.as_deref() == Some("trip"))
                    .unwrap()
                    .expenses
                    .as_str(),
            )
        })
        .collect();
    assert_eq!(tagged, [("EUR", "42.50"), ("USD", "10.00")]);

    let budgets = test.app.reports.budget_vs_actual(ctx, &nov).await.unwrap();
    let items = &budgets.currencies[0].items;
    let food = &items[0];
    assert_eq!(food.budget_id, Some(ledger.budget.to_string()));
    assert_eq!(
        (food.budgeted.as_str(), food.spent.as_str()),
        ("300.00", "42.50")
    );
    let without = items.last().unwrap();
    assert_eq!(
        (without.budget_id.clone(), without.spent.as_str()),
        (None, "17.25")
    );

    // A friend repaying part of it: a deposit on the budget lowers its
    // spending; a deposit without a budget is not unbudgeted spending.
    let friend = owned(&test, ctx, "Friend", "revenue", None, None).await;
    let pocket = owned(&test, ctx, "Pocket", "asset", None, Some(ctx.user_id)).await;
    let mut repaid = split(20, &friend, &pocket, "12.50");
    repaid.budget_id = Some(ledger.budget);
    for splits in [vec![repaid], vec![split(21, &friend, &pocket, "5.00")]] {
        test.app
            .transactions
            .create(ctx, Origin::Api, group(splits))
            .await
            .unwrap();
    }
    let budgets = test.app.reports.budget_vs_actual(ctx, &nov).await.unwrap();
    let items = &budgets.currencies[0].items;
    assert_eq!(items[0].spent, "30.00");
    assert_eq!(items.last().unwrap().spent, "17.25");
}

/// Budgeted and spent per currency and budget name.
async fn budget_totals(test: &TestApp, ctx: &HouseholdCtx) -> Vec<[String; 4]> {
    let nov = query(day(11, 1), day(11, 30), Interval::Month, Scope::Household);
    let report = test.app.reports.budget_vs_actual(ctx, &nov).await.unwrap();
    let mut totals = Vec::new();
    for c in report.currencies {
        for i in c.items {
            let name = i.name.unwrap_or_else(|| "none".into());
            totals.push([c.currency.clone(), name, i.budgeted, i.spent]);
        }
    }
    totals
}

#[tokio::test]
async fn budget_report_counts_foreign_amounts_like_the_limits_do() {
    let (test, setup) = with_household().await;
    let ctx = &setup.ctx;
    let dollars = account(&test, ctx, "Dollars", "asset", Some("USD")).await;
    let euros = account(&test, ctx, "Euros", "asset", None).await;
    let shop = account(&test, ctx, "Shop", "expense", None).await;
    let mut ids = Vec::new();
    for (name, currency) in [("Home", Some("EUR")), ("Trip", Some("USD")), ("Open", None)] {
        let input = NewBudget {
            name: name.into(),
            ..NewBudget::default()
        };
        let budgets = &test.app.budgets;
        let view = budgets.create(ctx, Origin::Api, input).await.unwrap();
        let id: BudgetId = view.id.parse().unwrap();
        if let Some(currency) = currency {
            let limit = NewBudgetLimit {
                start_date: day(11, 1),
                end_date: day(11, 30),
                amount: "100".into(),
                currency: Some(currency.into()),
                notes: None,
            };
            let created = budgets.create_limit(ctx, Origin::Api, id, limit).await;
            created.unwrap();
        }
        ids.push(id);
    }
    let (home, trip, open) = (Some(ids[0]), Some(ids[1]), Some(ids[2]));
    for (from, amount, foreign, budget) in [
        (&dollars, "11", Some(("10", "EUR")), home), // the limit's currency
        (&dollars, "5", None, home),                 // no euro amount: stays in USD
        (&euros, "20", Some(("22", "USD")), trip),   // the limit's currency
        (&dollars, "3", Some(("2", "EUR")), trip),   // already in the limit's currency
        (&dollars, "33", Some(("30", "EUR")), open), // no limit: the primary currency
        (&dollars, "44", Some(("40", "EUR")), None), // no budget: the primary currency
        (&euros, "1", Some(("2", "USD")), None),     // already in the primary currency
    ] {
        let mut s = split(5, from, &shop, amount);
        s.budget_id = budget;
        s.foreign_amount = foreign.map(|(amount, _)| amount.into());
        s.foreign_currency = foreign.map(|(_, currency)| currency.into());
        let input = group(vec![s]);
        let created = test.app.transactions.create(ctx, Origin::Api, input).await;
        created.unwrap();
    }

    assert_eq!(
        budget_totals(&test, ctx).await,
        [
            ["EUR", "Home", "100.00", "10.00"],
            ["EUR", "Open", "0.00", "30.00"],
            ["EUR", "none", "0.00", "41.00"],
            ["USD", "Home", "0.00", "5.00"],
            ["USD", "Trip", "100.00", "25.00"],
        ]
    );
}

#[tokio::test]
async fn net_worth_matches_account_balances() {
    let (test, setup) = with_household().await;
    let ctx = &setup.ctx;
    ledger(&test, ctx).await;

    let report = test
        .app
        .reports
        .net_worth(
            ctx,
            &query(day(11, 1), day(12, 31), Interval::Month, Scope::Household),
        )
        .await
        .unwrap();
    // Independently: incoming minus outgoing of every asset and liability
    // account in net worth, per account currency, up to a date.
    let balance = |currency: &str, until: &str| {
        format!(
            "SELECT COALESCE(SUM(CASE WHEN s.destination_account_id = a.id THEN s.amount_minor ELSE -s.amount_minor END), 0)
             FROM accounts a JOIN splits s ON a.id IN (s.source_account_id, s.destination_account_id)
             WHERE a.type IN ('asset', 'liability') AND a.include_net_worth = 1
               AND a.currency_code = '{currency}' AND s.date <= '{until}'"
        )
    };
    let eur = &report.currencies[0];
    assert_eq!(
        eur.opening,
        money(scalar(&test, &balance("EUR", "2026-10-31")).await)
    );
    assert_eq!(
        eur.intervals[0].value,
        money(scalar(&test, &balance("EUR", "2026-11-30")).await)
    );
    assert_eq!(
        eur.intervals[1].value,
        money(scalar(&test, &balance("EUR", "2026-12-31")).await)
    );
    assert_eq!(eur.intervals[1].change, "-800.00");
    assert_eq!(report.currencies[1].intervals[0].value, "40.00");

    let bad = query(day(11, 2), day(11, 1), Interval::Day, Scope::Household);
    assert!(matches!(
        test.app.reports.net_worth(ctx, &bad).await,
        Err(AppError::Invalid { .. })
    ));
}

/// November's cash flow as `(currency, income, expenses)` under `filter`.
async fn filtered_flow(
    test: &TestApp,
    ctx: &HouseholdCtx,
    filter: &ReportFilter,
) -> Result<Vec<(String, String, String)>, AppError> {
    let nov = query(day(11, 1), day(11, 30), Interval::Month, Scope::Household);
    let report = test.app.reports.cash_flow(ctx, &nov, filter).await?;
    Ok(report
        .currencies
        .into_iter()
        .map(|c| (c.currency, c.income, c.expenses))
        .collect())
}

fn row(currency: &str, income: &str, expenses: &str) -> (String, String, String) {
    (currency.into(), income.into(), expenses.into())
}

#[tokio::test]
async fn filters_narrow_cash_flow_like_the_transaction_list() {
    let (test, setup) = with_household().await;
    let ctx = &setup.ctx;
    let ledger = ledger(&test, ctx).await;
    let flow = |filter: ReportFilter| {
        let test = &test;
        async move { filtered_flow(test, ctx, &filter).await.unwrap() }
    };

    let by_account = flow(ReportFilter {
        account_id: Some(ledger.card),
        ..ReportFilter::default()
    })
    .await;
    assert_eq!(by_account, [row("EUR", "0.00", "17.25")]);

    let by_tag = flow(ReportFilter {
        tag_id: Some(ledger.trip),
        ..ReportFilter::default()
    })
    .await;
    assert_eq!(
        by_tag,
        [row("EUR", "0.00", "42.50"), row("USD", "0.00", "10.00")]
    );

    let by_budget = flow(ReportFilter {
        budget_id: Some(ledger.budget),
        ..ReportFilter::default()
    })
    .await;
    assert_eq!(by_budget, [row("EUR", "0.00", "42.50")]);

    // "No category" means withdrawals and deposits without one.
    let uncategorised = flow(ReportFilter {
        no_category: true,
        ..ReportFilter::default()
    })
    .await;
    assert_eq!(
        uncategorised,
        [row("EUR", "2500.00", "0.00"), row("USD", "50.00", "10.00")]
    );

    // "No budget" means withdrawals without one, never deposits.
    let unbudgeted = flow(ReportFilter {
        no_budget: true,
        ..ReportFilter::default()
    })
    .await;
    assert_eq!(
        unbudgeted,
        [row("EUR", "0.00", "17.25"), row("USD", "0.00", "10.00")]
    );

    let searched = flow(ReportFilter {
        q: Some("card to".into()),
        ..ReportFilter::default()
    })
    .await;
    assert_eq!(searched, [row("EUR", "0.00", "17.25")]);

    let unreconciled = flow(ReportFilter {
        reconciled: Some(true),
        ..ReportFilter::default()
    })
    .await;
    assert!(
        unreconciled.is_empty(),
        "nothing in the ledger is reconciled"
    );
}

#[tokio::test]
async fn an_amount_range_counts_only_splits_in_its_currency() {
    let (test, setup) = with_household().await;
    let ctx = &setup.ctx;
    ledger(&test, ctx).await;

    let large = ReportFilter {
        amount_min: Some("20".into()),
        ..ReportFilter::default()
    };
    assert_eq!(
        filtered_flow(&test, ctx, &large).await.unwrap(),
        [row("EUR", "2500.00", "42.50")]
    );

    let usd = ReportFilter {
        amount_max: Some("20".into()),
        currency: Some("USD".into()),
        ..ReportFilter::default()
    };
    assert_eq!(
        filtered_flow(&test, ctx, &usd).await.unwrap(),
        [row("USD", "0.00", "10.00")]
    );

    let reversed = ReportFilter {
        amount_min: Some("50".into()),
        amount_max: Some("10".into()),
        ..ReportFilter::default()
    };
    let error = filtered_flow(&test, ctx, &reversed).await.unwrap_err();
    assert!(
        matches!(error, AppError::Invalid { ref field, .. } if field == "amount_min"),
        "{error:?}"
    );
}

#[tokio::test]
async fn breakdowns_take_the_same_filters() {
    let (test, setup) = with_household().await;
    let ctx = &setup.ctx;
    let ledger = ledger(&test, ctx).await;
    let nov = query(day(11, 1), day(11, 30), Interval::Month, Scope::Household);
    let card_only = ReportFilter {
        account_id: Some(ledger.card),
        ..ReportFilter::default()
    };
    let names = |report: saldo_app::reports::BreakdownReport| -> Vec<(Option<String>, String)> {
        report
            .currencies
            .into_iter()
            .flat_map(|c| c.items)
            .map(|i| (i.name, i.expenses))
            .collect()
    };

    let by_category = test.app.reports.by_category(ctx, &nov, &card_only).await;
    assert_eq!(
        names(by_category.unwrap()),
        [(Some("Food".into()), "17.25".into())]
    );

    let trip_only = ReportFilter {
        tag_id: Some(ledger.trip),
        ..ReportFilter::default()
    };
    let by_payee = test
        .app
        .reports
        .by_counterparty(ctx, &nov, &trip_only)
        .await;
    assert_eq!(
        names(by_payee.unwrap()),
        [
            (Some("Groceries".into()), "42.50".into()),
            (Some("US shop".into()), "10.00".into())
        ]
    );

    let food_only = ReportFilter {
        category_id: Some(ledger.food),
        ..ReportFilter::default()
    };
    let by_tag = test.app.reports.by_tag(ctx, &nov, &food_only).await;
    let mut tags = names(by_tag.unwrap());
    tags.sort();
    assert_eq!(
        tags,
        [
            (None, "17.25".into()),
            (Some("trip".into()), "42.50".into())
        ],
        "the untagged card split and the tagged shop split"
    );
}
