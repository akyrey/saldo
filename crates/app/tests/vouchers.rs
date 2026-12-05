#![allow(clippy::unwrap_used)] // test helpers outside #[test] functions

mod common;

use common::*;
use saldo_app::accounts::{AccountUpdate, AccountView};
use saldo_app::ctx::{HouseholdCtx, Origin};
use saldo_app::currencies::{self, CurrencyView};
use saldo_app::error::AppError;
use saldo_app::transactions::{SplitInput, SplitView, TransactionGroupView, TransactionInput};
use saldo_app::vouchers::PlanInput;

/// A household whose meal vouchers live on a `TKT` account (one unit per
/// voucher, as imported from Firefly III), paid with Satispay for the rest.
struct Fixture {
    test: TestApp,
    ctx: HouseholdCtx,
    vouchers: AccountView,
    satispay: AccountView,
    employer: AccountView,
    restaurant: AccountView,
}

async fn fixture(held: &str) -> Fixture {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let mut conn = test.app.pool.acquire().await.unwrap();
    let ticket = CurrencyView {
        code: "TKT".into(),
        name: "Meal voucher".into(),
        symbol: "T".into(),
        decimal_places: 0,
    };
    currencies::ensure(&mut conn, &ticket).await.unwrap();
    drop(conn);
    let vouchers = account(&test, &ctx, "Meal vouchers", "asset", Some("TKT")).await;
    let employer = account(&test, &ctx, "Employer", "revenue", Some("TKT")).await;
    let satispay = account(&test, &ctx, "Satispay", "asset", None).await;
    let restaurant = account(&test, &ctx, "Restaurant", "expense", None).await;
    let f = Fixture {
        test,
        ctx,
        vouchers,
        satispay,
        employer,
        restaurant,
    };
    let receive = split(1, &f.employer, &f.vouchers, held);
    create(&f, vec![receive]).await;
    put_plan(&f, &["10.00"], None).await;
    f
}

async fn put_plan(f: &Fixture, values: &[&str], max: Option<i64>) {
    f.test
        .app
        .vouchers
        .put_plan(
            &f.ctx,
            Origin::Api,
            account_id(&f.vouchers),
            plan(f, values, max),
        )
        .await
        .unwrap();
}

fn plan(f: &Fixture, values: &[&str], max: Option<i64>) -> PlanInput {
    PlanInput {
        face_values: values.iter().map(|v| v.to_string()).collect(),
        remainder_account_id: account_id(&f.satispay),
        max_per_payment: max,
    }
}

async fn create(f: &Fixture, splits: Vec<SplitInput>) -> TransactionGroupView {
    f.test
        .app
        .transactions
        .create(
            &f.ctx,
            Origin::Api,
            TransactionInput {
                title: None,
                splits,
                allow_inactive_accounts: false,
            },
        )
        .await
        .unwrap()
}

/// A meal paid "with vouchers": one voucher typed in, the value in euros.
fn meal(f: &Fixture, euros: &str) -> SplitInput {
    SplitInput {
        foreign_amount: Some(euros.to_string()),
        foreign_currency: Some("EUR".to_string()),
        ..split(13, &f.vouchers, &f.restaurant, "1")
    }
}

async fn pay(f: &Fixture, euros: &str) -> TransactionGroupView {
    create(f, vec![meal(f, euros)]).await
}

/// (source name, amount, currency, foreign amount) of each split.
fn summary<'a>(
    f: &'a Fixture,
    splits: &[SplitView],
) -> Vec<(&'a str, String, String, Option<String>)> {
    splits
        .iter()
        .map(|s| {
            let source = if s.source_account_id == f.vouchers.id {
                "vouchers"
            } else if s.source_account_id == f.satispay.id {
                "satispay"
            } else {
                "other"
            };
            (
                source,
                s.amount.clone(),
                s.currency.clone(),
                s.foreign_amount.clone(),
            )
        })
        .collect()
}

fn row(
    source: &str,
    amount: &str,
    currency: &str,
    foreign: Option<&str>,
) -> (&'static str, String, String, Option<String>) {
    let source = if source == "vouchers" {
        "vouchers"
    } else {
        "satispay"
    };
    (
        source,
        amount.to_string(),
        currency.to_string(),
        foreign.map(str::to_string),
    )
}

#[tokio::test]
async fn fourteen_euros_are_one_voucher_and_four_from_satispay() {
    let f = fixture("20").await;

    let created = pay(&f, "14.00").await;

    assert_eq!(
        summary(&f, &created.splits),
        vec![
            row("vouchers", "1", "TKT", Some("10.00")),
            row("satispay", "4.00", "EUR", None),
        ]
    );
    let rest = &created.splits[1];
    assert_eq!(rest.destination_account_id, f.restaurant.id);
    assert_eq!(rest.date, "2026-11-13");
    assert_eq!(
        created.title.as_deref(),
        Some("Meal vouchers to Restaurant")
    );
}

#[tokio::test]
async fn as_many_vouchers_as_possible_are_used() {
    let f = fixture("20").await;

    let created = pay(&f, "35.50").await;

    assert_eq!(
        summary(&f, &created.splits),
        vec![
            row("vouchers", "3", "TKT", Some("30.00")),
            row("satispay", "5.50", "EUR", None),
        ]
    );
}

#[tokio::test]
async fn an_exact_amount_needs_no_rest() {
    let f = fixture("20").await;
    put_plan(&f, &["8.00", "10.00"], None).await;

    let created = pay(&f, "16.00").await;

    assert_eq!(
        summary(&f, &created.splits),
        vec![row("vouchers", "2", "TKT", Some("16.00"))]
    );
    assert_eq!(created.title, None);
}

#[tokio::test]
async fn the_cap_per_payment_limits_the_vouchers() {
    let f = fixture("20").await;
    put_plan(&f, &["10.00"], Some(8)).await;

    let created = pay(&f, "100.00").await;

    assert_eq!(
        summary(&f, &created.splits),
        vec![
            row("vouchers", "8", "TKT", Some("80.00")),
            row("satispay", "20.00", "EUR", None),
        ]
    );
}

#[tokio::test]
async fn no_more_vouchers_are_used_than_the_account_holds() {
    let f = fixture("2").await;

    let created = pay(&f, "35.00").await;

    assert_eq!(
        summary(&f, &created.splits),
        vec![
            row("vouchers", "2", "TKT", Some("20.00")),
            row("satispay", "15.00", "EUR", None),
        ]
    );
}

#[tokio::test]
async fn splits_of_one_group_share_the_vouchers_left() {
    let f = fixture("3").await;

    let created = create(&f, vec![meal(&f, "20.00"), meal(&f, "20.00")]).await;

    assert_eq!(
        summary(&f, &created.splits),
        vec![
            row("vouchers", "2", "TKT", Some("20.00")),
            row("vouchers", "1", "TKT", Some("10.00")),
            row("satispay", "10.00", "EUR", None),
        ]
    );
}

#[tokio::test]
async fn without_vouchers_left_satispay_pays_everything() {
    let f = fixture("1").await;
    pay(&f, "10.00").await;

    let created = pay(&f, "14.00").await;

    assert_eq!(
        summary(&f, &created.splits),
        vec![row("satispay", "14.00", "EUR", None)]
    );
}

#[tokio::test]
async fn an_amount_below_every_voucher_is_paid_by_satispay() {
    let f = fixture("20").await;

    let created = pay(&f, "6.00").await;

    assert_eq!(
        summary(&f, &created.splits),
        vec![row("satispay", "6.00", "EUR", None)]
    );
}

#[tokio::test]
async fn splits_that_do_not_qualify_are_left_alone() {
    let f = fixture("20").await;
    // No euro value: the vouchers were counted by hand.
    let counted = split(13, &f.vouchers, &f.restaurant, "2");
    let created = create(&f, vec![counted]).await;
    assert_eq!(
        summary(&f, &created.splits),
        vec![row("vouchers", "2", "TKT", None)]
    );
    // Not a withdrawal: moving vouchers to another asset account.
    let other = account(&f.test, &f.ctx, "Spare vouchers", "asset", Some("TKT")).await;
    let moved = create(&f, vec![split(13, &f.vouchers, &other, "1")]).await;
    assert_eq!(moved.splits.len(), 1);
}

#[tokio::test]
async fn updates_and_imports_are_never_split() {
    let f = fixture("20").await;
    let mut conn = f.test.app.pool.acquire().await.unwrap();
    let imported = f
        .test
        .app
        .transactions
        .create_in(
            &mut conn,
            &f.ctx,
            Origin::Import,
            group(vec![meal(&f, "14.00")]),
        )
        .await
        .unwrap();
    drop(conn);
    assert_eq!(imported.splits.len(), 1);

    let id = imported.id.parse().unwrap();
    let replaced = f
        .test
        .app
        .transactions
        .replace(&f.ctx, Origin::Api, id, group(vec![meal(&f, "24.00")]))
        .await
        .unwrap();
    assert_eq!(replaced.splits.len(), 1);
}

#[tokio::test]
async fn a_money_voucher_account_is_split_by_amount() {
    let f = fixture("20").await;
    let card = account(&f.test, &f.ctx, "Voucher card", "asset", None).await;
    let topup = account(&f.test, &f.ctx, "Employer EUR", "revenue", None).await;
    create(&f, vec![split(1, &topup, &card, "25.00")]).await;
    let input = PlanInput {
        face_values: vec!["8.00".to_string()],
        remainder_account_id: account_id(&f.satispay),
        max_per_payment: None,
    };
    let (view, _) = f
        .test
        .app
        .vouchers
        .put_plan(&f.ctx, Origin::Api, account_id(&card), input)
        .await
        .unwrap();
    assert!(!view.counts_vouchers);

    let created = create(&f, vec![split(13, &card, &f.restaurant, "30.00")]).await;

    // 25.00 left on the card: three 8.00 vouchers.
    let parts: Vec<_> = created
        .splits
        .iter()
        .map(|s| (s.source_account_id.clone(), s.amount.clone()))
        .collect();
    assert_eq!(
        parts,
        vec![
            (card.id.clone(), "24.00".to_string()),
            (f.satispay.id.clone(), "6.00".to_string()),
        ]
    );
}

#[tokio::test]
async fn plans_are_stored_checked_and_announced() {
    let f = fixture("20").await;
    let id = account_id(&f.vouchers);

    let (view, created) = f
        .test
        .app
        .vouchers
        .put_plan(
            &f.ctx,
            Origin::Api,
            id,
            plan(&f, &["10.00", "8.00", "10.00"], Some(8)),
        )
        .await
        .unwrap();
    assert!(!created);
    assert_eq!(view.face_values, vec!["8.00", "10.00"]);
    assert_eq!(view.currency, "EUR");
    assert_eq!(view.max_per_payment, Some(8));
    assert!(view.counts_vouchers);
    assert_eq!(
        last_event(&f.test, &f.ctx).await.event_type,
        "voucher_plan.updated"
    );
    assert_eq!(
        f.test.app.vouchers.get_plan(&f.ctx, id).await.unwrap(),
        view
    );

    for (values, max) in [
        (vec![], None),
        (vec!["0"], None),
        (vec!["8.001"], None),
        (vec!["8"], Some(0)),
    ] {
        let result = f
            .test
            .app
            .vouchers
            .put_plan(&f.ctx, Origin::Api, id, plan(&f, &values, max))
            .await;
        assert!(
            matches!(result, Err(AppError::Invalid { .. })),
            "{values:?} {max:?}"
        );
    }
    let to_itself = PlanInput {
        remainder_account_id: id,
        ..plan(&f, &["8"], None)
    };
    let result = f
        .test
        .app
        .vouchers
        .put_plan(&f.ctx, Origin::Api, id, to_itself)
        .await;
    assert!(matches!(result, Err(AppError::Invalid { .. })));
    let on_expense = f
        .test
        .app
        .vouchers
        .put_plan(
            &f.ctx,
            Origin::Api,
            account_id(&f.restaurant),
            plan(&f, &["8"], None),
        )
        .await;
    assert!(matches!(on_expense, Err(AppError::Invalid { .. })));

    f.test
        .app
        .vouchers
        .delete_plan(&f.ctx, Origin::Api, id)
        .await
        .unwrap();
    assert_eq!(
        last_event(&f.test, &f.ctx).await.event_type,
        "voucher_plan.deleted"
    );
    assert!(matches!(
        f.test.app.vouchers.get_plan(&f.ctx, id).await,
        Err(AppError::NotFound)
    ));
    assert_eq!(pay(&f, "14.00").await.splits.len(), 1);
}

#[tokio::test]
async fn plans_belong_to_one_household() {
    let f = fixture("20").await;
    let other = other_household(&f.test).await;
    let id = account_id(&f.vouchers);
    assert!(matches!(
        f.test.app.vouchers.get_plan(&other, id).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        f.test
            .app
            .vouchers
            .put_plan(&other, Origin::Api, id, plan(&f, &["8"], None))
            .await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
async fn the_rest_account_must_stay_active_and_cannot_be_deleted() {
    let f = fixture("20").await;
    let id = account_id(&f.satispay);
    let archive = AccountUpdate {
        active: Some(false),
        ..AccountUpdate::default()
    };
    let result = f
        .test
        .app
        .accounts
        .update(&f.ctx, Origin::Api, id, archive)
        .await;
    assert!(matches!(result, Err(AppError::Conflict(_))));
    let result = f.test.app.accounts.delete(&f.ctx, Origin::Api, id).await;
    assert!(matches!(result, Err(AppError::Conflict(_))));
}

#[tokio::test]
async fn plans_are_exported() {
    let f = fixture("20").await;
    let document = f.test.app.export.json(&f.ctx).await.unwrap();
    assert_eq!(document.voucher_plans.len(), 1);
    assert_eq!(document.voucher_plans[0].account_id, f.vouchers.id);
}
