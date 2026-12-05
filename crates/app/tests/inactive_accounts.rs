#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

//! Rule 8 (both accounts active) is a warning a person can bypass: fixing
//! old transactions must work after their accounts were archived.

mod common;

use common::*;
use saldo_app::accounts::{AccountUpdate, AccountView};
use saldo_app::ctx::{HouseholdCtx, Origin};
use saldo_app::error::AppError;
use saldo_app::transactions::{TransactionGroupView, TransactionInput};
use saldo_core::GroupId;

async fn archive(test: &TestApp, ctx: &HouseholdCtx, account: &AccountView) {
    let update = AccountUpdate {
        active: Some(false),
        ..AccountUpdate::default()
    };
    test.app
        .accounts
        .update(ctx, Origin::Api, account_id(account), update)
        .await
        .unwrap();
}

/// A withdrawal from `Old account` to `Food`, then `Old account` archived.
async fn archived_group(test: &TestApp, ctx: &HouseholdCtx) -> TransactionGroupView {
    let old = account(test, ctx, "Old account", "asset", None).await;
    let food = account(test, ctx, "Food", "expense", None).await;
    let view = test
        .app
        .transactions
        .create(ctx, Origin::Api, group(vec![split(1, &old, &food, "5")]))
        .await
        .unwrap();
    archive(test, ctx, &old).await;
    view
}

fn edited(view: &TransactionGroupView, allow: bool) -> TransactionInput {
    let mut input = saldo_app::transactions::input_from_view(view).unwrap();
    input.splits[0].description = "Fixed description".to_string();
    input.allow_inactive_accounts = allow;
    input
}

fn group_id(view: &TransactionGroupView) -> GroupId {
    view.id.parse().unwrap()
}

#[tokio::test]
async fn updating_a_group_on_an_archived_account_warns_unless_allowed() {
    let (test, setup) = with_household().await;
    let view = archived_group(&test, &setup.ctx).await;
    let transactions = &test.app.transactions;

    let refused = transactions
        .replace(
            &setup.ctx,
            Origin::Api,
            group_id(&view),
            edited(&view, false),
        )
        .await;
    let codes: Vec<_> = match refused {
        Err(AppError::Validation(errors)) => errors.iter().map(|e| e.code()).collect(),
        other => panic!("expected validation errors, got {other:?}"),
    };
    assert_eq!(codes, ["account_inactive"]);

    let saved = transactions
        .replace(
            &setup.ctx,
            Origin::Api,
            group_id(&view),
            edited(&view, true),
        )
        .await
        .unwrap();
    assert_eq!(saved.splits[0].description, "Fixed description");
    assert_eq!(saved.splits[0].id, view.splits[0].id);
    let event = last_event(&test, &setup.ctx).await;
    assert_eq!(event.event_type, "transaction.updated");
}

#[tokio::test]
async fn allowing_archived_accounts_still_checks_the_other_rules() {
    let (test, setup) = with_household().await;
    let view = archived_group(&test, &setup.ctx).await;
    let mut input = edited(&view, true);
    input.splits[0].amount = "0".to_string();

    let result = test
        .app
        .transactions
        .replace(&setup.ctx, Origin::Api, group_id(&view), input)
        .await;

    let codes: Vec<_> = match result {
        Err(AppError::Validation(errors)) => errors.iter().map(|e| e.code()).collect(),
        other => panic!("expected validation errors, got {other:?}"),
    };
    assert_eq!(codes, ["amount_not_positive"]);
}
