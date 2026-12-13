#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

//! Quick capture copies budget and tags from an earlier payment, found by
//! the payee and the account, or by its description. The test clock reads
//! 2026-11-13.

mod common;

use common::*;
use saldo_app::accounts::AccountView;
use saldo_app::budgets::NewBudget;
use saldo_app::capture::{CaptureOverrides, CaptureProposal, CaptureRequest};
use saldo_app::ctx::{HouseholdCtx, Origin};
use saldo_app::tags::NewTag;
use saldo_core::TagId;

struct Home {
    test: TestApp,
    ctx: HouseholdCtx,
    satispay: AccountView,
    widiba: AccountView,
    amazon: AccountView,
    groceries: String,
    books: String,
    online: String,
    reading: String,
}

/// Payments to "Amazon": "Kindle" from Satispay on the 2nd (budget Books,
/// tag reading), "Spesa Amazon" from Widiba on the 5th (budget Groceries,
/// tag online).
async fn home() -> Home {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let satispay = account(&test, &ctx, "Satispay", "asset", None).await;
    let widiba = account(&test, &ctx, "Widiba Conto", "asset", None).await;
    let amazon = account(&test, &ctx, "Amazon", "expense", None).await;
    let groceries = budget(&test, &ctx, "Groceries").await;
    let books = budget(&test, &ctx, "Books").await;
    let online = tag(&test, &ctx, "online").await;
    let reading = tag(&test, &ctx, "reading").await;
    let home = Home {
        test,
        ctx,
        satispay,
        widiba,
        amazon,
        groceries,
        books,
        online,
        reading,
    };
    pay(
        &home,
        2,
        &home.satispay,
        "Kindle",
        &home.books,
        &home.reading,
    )
    .await;
    pay(
        &home,
        5,
        &home.widiba,
        "Spesa Amazon",
        &home.groceries,
        &home.online,
    )
    .await;
    home
}

async fn budget(test: &TestApp, ctx: &HouseholdCtx, name: &str) -> String {
    let input = NewBudget {
        name: name.into(),
        ..NewBudget::default()
    };
    let view = test.app.budgets.create(ctx, Origin::Api, input).await;
    view.unwrap().id
}

async fn tag(test: &TestApp, ctx: &HouseholdCtx, name: &str) -> String {
    let input = NewTag {
        name: name.into(),
        description: None,
    };
    test.app
        .tags
        .create(ctx, Origin::Api, input)
        .await
        .unwrap()
        .id
}

async fn pay(h: &Home, day: u32, from: &AccountView, description: &str, budget: &str, tag: &str) {
    let mut payment = split(day, from, &h.amazon, "10");
    payment.description = description.into();
    payment.budget_id = Some(budget.parse().unwrap());
    payment.tag_ids = vec![tag.parse().unwrap()];
    let input = group(vec![payment]);
    h.test
        .app
        .transactions
        .create(&h.ctx, Origin::Api, input)
        .await
        .unwrap();
}

async fn preview(h: &Home, line: &str) -> CaptureProposal {
    let request = CaptureRequest {
        text: Some(line.into()),
        ..CaptureRequest::default()
    };
    h.test.app.capture.preview(&h.ctx, &request).await.unwrap()
}

fn tag_ids(proposal: &CaptureProposal) -> Vec<String> {
    proposal.tags.iter().map(|t| t.id.clone()).collect()
}

fn budget_id(proposal: &CaptureProposal) -> Option<String> {
    proposal.budget.as_ref().map(|b| b.id.clone())
}

#[tokio::test]
async fn copies_budget_and_tags_from_the_payees_last_payment() {
    let h = home().await;
    let proposal = preview(&h, "12 amazon").await;
    assert_eq!(proposal.payee.id.as_deref(), Some(h.amazon.id.as_str()));
    assert_eq!(proposal.account.id, h.widiba.id);
    assert_eq!(budget_id(&proposal), Some(h.groceries.clone()));
    assert_eq!(tag_ids(&proposal), std::slice::from_ref(&h.online));
    assert_eq!(proposal.tags[0].name, "online");
}

#[tokio::test]
async fn saving_books_the_proposed_budget_and_tags() {
    let h = home().await;
    let request = CaptureRequest {
        text: Some("12 amazon".into()),
        ..CaptureRequest::default()
    };
    let view = h
        .test
        .app
        .capture
        .capture(
            &h.ctx,
            Origin::Api,
            &request,
            CaptureOverrides::default(),
            None,
        )
        .await
        .unwrap();
    let split = &view.splits[0];
    assert_eq!(split.budget_id.as_deref(), Some(h.groceries.as_str()));
    assert_eq!(split.tag_ids, std::slice::from_ref(&h.online));
}

#[tokio::test]
async fn tag_overrides_replace_or_clear_the_proposed_tags() {
    let h = home().await;
    let request = CaptureRequest {
        text: Some("12 amazon".into()),
        ..CaptureRequest::default()
    };
    let save = |tags: Vec<TagId>| {
        let overrides = CaptureOverrides {
            tag_ids: Some(tags),
            ..CaptureOverrides::default()
        };
        let (h, request) = (&h, &request);
        async move {
            let view = h
                .test
                .app
                .capture
                .capture(&h.ctx, Origin::Api, request, overrides, None);
            view.await.unwrap().splits[0].tag_ids.clone()
        }
    };
    let reading: TagId = h.reading.parse().unwrap();
    assert_eq!(save(vec![reading]).await, std::slice::from_ref(&h.reading));
    assert!(save(Vec::new()).await.is_empty(), "an empty list clears");
}

#[tokio::test]
async fn prefers_the_last_payment_from_the_named_account() {
    let h = home().await;
    let proposal = preview(&h, "12 amazon satispay").await;
    assert_eq!(proposal.account.id, h.satispay.id);
    assert_eq!(budget_id(&proposal), Some(h.books.clone()));
    assert_eq!(tag_ids(&proposal), std::slice::from_ref(&h.reading));
    assert_eq!(proposal.description, "Kindle");
}

#[tokio::test]
async fn an_account_that_never_paid_the_payee_takes_the_payees_last_payment() {
    let h = home().await;
    let cash = account(&h.test, &h.ctx, "Contanti", "asset", None).await;
    let proposal = preview(&h, "12 amazon contanti").await;
    assert_eq!(proposal.account.id, cash.id);
    assert_eq!(budget_id(&proposal), Some(h.groceries.clone()));
}

#[tokio::test]
async fn a_past_description_finds_payee_and_defaults() {
    let h = home().await;
    let proposal = preview(&h, "9,99 kindle").await;
    assert_eq!(proposal.payee.id.as_deref(), Some(h.amazon.id.as_str()));
    assert_eq!(proposal.account.id, h.satispay.id);
    assert_eq!(proposal.description, "Kindle");
    assert_eq!(budget_id(&proposal), Some(h.books.clone()));
    assert_eq!(tag_ids(&proposal), std::slice::from_ref(&h.reading));
}

#[tokio::test]
async fn a_description_beats_a_payee_found_inside_the_text() {
    let h = home().await;
    // A newer "Kindle" payment, so the payee's last payment is not the
    // "Spesa Amazon" one.
    pay(&h, 8, &h.satispay, "Kindle", &h.books, &h.reading).await;
    let proposal = preview(&h, "30 SPESA AMAZON").await;
    assert_eq!(proposal.payee.id.as_deref(), Some(h.amazon.id.as_str()));
    assert_eq!(proposal.description, "Spesa Amazon");
    assert_eq!(budget_id(&proposal), Some(h.groceries.clone()));
}

#[tokio::test]
async fn a_description_prefers_the_named_accounts_payment() {
    let h = home().await;
    pay(&h, 9, &h.widiba, "Kindle", &h.groceries, &h.online).await;
    let proposal = preview(&h, "9,99 kindle satispay").await;
    assert_eq!(budget_id(&proposal), Some(h.books.clone()));
    let proposal = preview(&h, "9,99 kindle").await;
    assert_eq!(proposal.account.id, h.widiba.id, "the newest otherwise");
}

#[tokio::test]
async fn a_payee_named_exactly_beats_a_description() {
    let h = home().await;
    let kindle = account(&h.test, &h.ctx, "Kindle", "expense", None).await;
    let proposal = preview(&h, "9,99 kindle satispay").await;
    assert_eq!(proposal.payee.id.as_deref(), Some(kindle.id.as_str()));
    assert!(proposal.budget.is_none(), "Kindle was never paid");
    assert!(proposal.tags.is_empty());
}

#[tokio::test]
async fn income_carries_tags_but_no_budget() {
    let h = home().await;
    let employer = account(&h.test, &h.ctx, "ACME", "revenue", None).await;
    let mut salary = split(3, &employer, &h.widiba, "1200");
    salary.description = "Stipendio".into();
    salary.tag_ids = vec![h.online.parse().unwrap()];
    let input = group(vec![salary]);
    h.test
        .app
        .transactions
        .create(&h.ctx, Origin::Api, input)
        .await
        .unwrap();
    let proposal = preview(&h, "+1200 stipendio").await;
    assert_eq!(proposal.kind, "deposit");
    assert_eq!(proposal.payee.id.as_deref(), Some(employer.id.as_str()));
    assert_eq!(tag_ids(&proposal), std::slice::from_ref(&h.online));
    assert!(proposal.budget.is_none());
}
