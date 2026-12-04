#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

//! Quick capture (Phase 15). The test clock reads 2026-11-13.

mod common;

use common::*;
use saldo_app::accounts::AccountView;
use saldo_app::capture::{CaptureOverrides, CapturePhoto, CaptureRequest};
use saldo_app::categories::NewCategory;
use saldo_app::ctx::{HouseholdCtx, Origin};
use saldo_app::error::AppError;

struct Home {
    test: TestApp,
    ctx: HouseholdCtx,
    satispay: AccountView,
    widiba: AccountView,
    bar: AccountView,
    food: String,
}

/// Two own accounts, the payee "Bar Roma" last paid from Widiba with the
/// category "Eating out".
async fn home() -> Home {
    let (mut test, setup) = with_household().await;
    let dir = std::env::temp_dir().join(format!("saldo-capture-{}", std::process::id()));
    test.app = test.app.with_data_dir(dir);
    let ctx = setup.ctx;
    let satispay = account(&test, &ctx, "Satispay", "asset", None).await;
    let widiba = account(&test, &ctx, "Widiba Conto", "asset", None).await;
    let bar = account(&test, &ctx, "Bar Roma", "expense", None).await;
    let food = test
        .app
        .categories
        .create(
            &ctx,
            Origin::Api,
            NewCategory {
                name: "Eating out".into(),
                notes: None,
                color: None,
            },
        )
        .await
        .unwrap()
        .id;
    let mut old = split(2, &widiba, &bar, "3");
    old.description = "Caffè al bar".into();
    old.category_id = Some(food.parse().unwrap());
    test.app
        .transactions
        .create(&ctx, Origin::Api, group(vec![old]))
        .await
        .unwrap();
    Home {
        test,
        ctx,
        satispay,
        widiba,
        bar,
        food,
    }
}

fn text(line: &str) -> CaptureRequest {
    CaptureRequest {
        text: Some(line.into()),
        ..CaptureRequest::default()
    }
}

fn field(error: AppError) -> String {
    match error {
        AppError::Invalid { field, .. } => field,
        other => panic!("expected a validation error, got {other:?}"),
    }
}

#[tokio::test]
async fn copies_account_category_and_description_from_the_payee_history() {
    let h = home().await;
    let proposal = h
        .test
        .app
        .capture
        .preview(&h.ctx, &text("4,50 bar roma"))
        .await
        .unwrap();
    assert_eq!(proposal.kind, "withdrawal");
    assert_eq!(proposal.amount, "4.50");
    assert_eq!(proposal.date, "2026-11-13");
    assert_eq!(proposal.account.id, h.widiba.id, "the account of last time");
    assert_eq!(proposal.payee.id.as_deref(), Some(h.bar.id.as_str()));
    assert_eq!(proposal.category.map(|c| c.id), Some(h.food.clone()));
    assert_eq!(proposal.description, "Caffè al bar");
}

#[tokio::test]
async fn an_account_word_wins_over_history_and_is_not_the_payee() {
    let h = home().await;
    let proposal = h
        .test
        .app
        .capture
        .preview(&h.ctx, &text("4.50 bar roma satispay ieri"))
        .await
        .unwrap();
    assert_eq!(proposal.account.id, h.satispay.id);
    assert_eq!(proposal.payee.name, "Bar Roma");
    assert_eq!(proposal.date, "2026-11-12");
}

#[tokio::test]
async fn a_wallet_card_name_and_merchant_find_account_and_payee() {
    let h = home().await;
    let request = CaptureRequest {
        amount: Some("€ 12,30".into()),
        payee: Some("BAR ROMA SRL".into()),
        account: Some("widiba".into()),
        ..CaptureRequest::default()
    };
    let proposal = h.test.app.capture.preview(&h.ctx, &request).await.unwrap();
    assert_eq!(proposal.amount, "12.30");
    assert_eq!(proposal.account.id, h.widiba.id);
    assert_eq!(proposal.payee.id.as_deref(), Some(h.bar.id.as_str()));
}

#[tokio::test]
async fn saves_with_a_new_payee_a_photo_and_overrides() {
    let h = home().await;
    let photo = CapturePhoto {
        filename: "receipt.jpg".into(),
        mime_type: "image/jpeg".into(),
        bytes: vec![0xFF, 0xD8, 0xFF],
    };
    let overrides = CaptureOverrides {
        category_id: Some(h.food.parse().unwrap()),
        description: Some("Pranzo".into()),
        ..CaptureOverrides::default()
    };
    let view = h
        .test
        .app
        .capture
        .capture(
            &h.ctx,
            Origin::Api,
            &text("18 Trattoria Da Mario satispay"),
            overrides,
            Some(photo),
        )
        .await
        .unwrap();
    let split = &view.splits[0];
    assert_eq!(split.source_account_id, h.satispay.id);
    assert_eq!(split.amount, "18.00");
    assert_eq!(split.description, "Pranzo");
    assert_eq!(split.category_id.as_deref(), Some(h.food.as_str()));
    assert_eq!(split.meta["captured"], "quick_capture");
    let payee = h
        .test
        .app
        .accounts
        .get(&h.ctx, split.destination_account_id.parse().unwrap())
        .await
        .unwrap();
    assert_eq!(
        (payee.name.as_str(), payee.account_type.as_str()),
        ("Trattoria Da Mario", "expense")
    );
    let files = h
        .test
        .app
        .attachments
        .list_for(&h.ctx, "split", &split.id)
        .await
        .unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].filename, "receipt.jpg");
}

#[tokio::test]
async fn income_books_a_deposit_from_a_payer() {
    let h = home().await;
    let view = h
        .test
        .app
        .capture
        .capture(
            &h.ctx,
            Origin::Api,
            &text("+1200 stipendio widiba"),
            CaptureOverrides::default(),
            None,
        )
        .await
        .unwrap();
    let split = &view.splits[0];
    assert_eq!(split.kind, "deposit");
    assert_eq!(split.destination_account_id, h.widiba.id);
    assert_eq!(split.description, "stipendio");
}

#[tokio::test]
async fn a_bad_photo_rolls_back_the_transaction_and_the_new_payee() {
    let h = home().await;
    let before = count(&h.test, "accounts").await;
    let photo = CapturePhoto {
        filename: "x.exe".into(),
        mime_type: "application/x-msdownload".into(),
        bytes: vec![1],
    };
    let result = h
        .test
        .app
        .capture
        .capture(
            &h.ctx,
            Origin::Api,
            &text("5 Nuovo Posto satispay"),
            CaptureOverrides::default(),
            Some(photo),
        )
        .await;
    assert!(result.is_err());
    assert_eq!(count(&h.test, "accounts").await, before);
    assert_eq!(count(&h.test, "splits").await, 1);
}

#[tokio::test]
async fn says_which_part_is_missing() {
    let h = home().await;
    let preview = |request: CaptureRequest| {
        let h = &h;
        async move {
            h.test
                .app
                .capture
                .preview(&h.ctx, &request)
                .await
                .unwrap_err()
        }
    };
    assert_eq!(field(preview(text("caffè")).await), "text", "no amount");
    assert_eq!(
        field(preview(text("4.50 satispay")).await),
        "text",
        "no payee"
    );
    assert_eq!(
        field(preview(text("4.50 posto nuovo")).await),
        "account",
        "no account"
    );
    let wrong_card = CaptureRequest {
        account: Some("Amex".into()),
        ..text("4 bar roma")
    };
    assert_eq!(field(preview(wrong_card).await), "account");
    assert_eq!(field(preview(CaptureRequest::default()).await), "text");
    let not_amount = CaptureRequest {
        amount: Some("abc".into()),
        ..CaptureRequest::default()
    };
    assert_eq!(field(preview(not_amount).await), "amount");
}

#[tokio::test]
async fn other_households_accounts_are_invisible() {
    let h = home().await;
    let other = other_household(&h.test).await;
    let foreign = CaptureRequest {
        account_id: Some(account_id(&h.satispay)),
        ..text("4 bar")
    };
    let error = h
        .test
        .app
        .capture
        .preview(&other, &foreign)
        .await
        .unwrap_err();
    assert_eq!(field(error), "account_id");
    let _ = &h.bar;
}
