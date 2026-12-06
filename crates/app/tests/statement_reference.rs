#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

//! Creating a statement line like an existing transaction.

mod common;

use std::collections::BTreeMap;

use common::*;
use saldo_app::accounts::{AccountUpdate, AccountView};
use saldo_app::budgets::NewBudget;
use saldo_app::categories::NewCategory;
use saldo_app::ctx::{HouseholdCtx, Origin};
use saldo_app::error::AppError;
use saldo_app::statements::parse::{AmountColumns, Mapping};
use saldo_app::statements::{ImportDetail, LineUpdate, LineView, ProfileInput, UploadInput};
use saldo_app::tags::NewTag;
use saldo_app::transactions::{SplitInput, SplitView};

struct Fixture {
    test: TestApp,
    ctx: HouseholdCtx,
    checking: AccountView,
    card: AccountView,
    netflix: AccountView,
    draft: ImportDetail,
}

/// A draft on Checking: line 0 takes 12.99 out, line 1 brings 5.00 in.
async fn fixture() -> Fixture {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let checking = account(&test, &ctx, "Checking", "asset", None).await;
    let card = account(&test, &ctx, "Card", "liability", None).await;
    let netflix = account(&test, &ctx, "Netflix", "expense", None).await;
    let one = |name: &str| vec![name.to_string()];
    let mut mapping = Mapping::mediobanca();
    mapping.date_column = one("Data");
    mapping.value_date_column = None;
    mapping.amount = AmountColumns::Signed {
        column: one("Importo"),
    };
    mapping.description_columns = vec![one("Descrizione")];
    mapping.currency_column = None;
    let profile = ProfileInput {
        name: "Bank".to_string(),
        account_id: Some(checking.id.clone()),
        format: "csv".to_string(),
        mapping,
        part_accounts: BTreeMap::new(),
        transfer_rules: vec![],
    };
    let statements = &test.app.statements;
    let profile = statements
        .create_profile(&ctx, Origin::Api, profile)
        .await
        .unwrap();
    let upload = UploadInput {
        account_id: None,
        profile_id: profile.id,
        filename: "s.csv".to_string(),
        bytes:
            b"Data;Descrizione;Importo\n20/11/2026;SDD NFLX 0042;-12,99\n21/11/2026;REFUND;5,00\n"
                .to_vec(),
    };
    let draft = statements.upload(&ctx, Origin::Api, upload).await.unwrap();
    Fixture {
        test,
        ctx,
        checking,
        card,
        netflix,
        draft,
    }
}

impl Fixture {
    async fn book(&self, split: SplitInput) -> SplitView {
        let view = self
            .test
            .app
            .transactions
            .create(&self.ctx, Origin::Api, group(vec![split]))
            .await
            .unwrap();
        view.splits[0].clone()
    }

    /// A payment to Netflix from `source` with a category, a budget and a tag.
    async fn subscription(&self, source: &AccountView) -> SplitView {
        let (app, ctx) = (&self.test.app, &self.ctx);
        let category = NewCategory {
            name: "Streaming".to_string(),
            notes: None,
            color: None,
        };
        let category = app.categories.create(ctx, Origin::Api, category).await;
        let budget = NewBudget {
            name: "Fun".to_string(),
            ..NewBudget::default()
        };
        let budget = app.budgets.create(ctx, Origin::Api, budget).await;
        let tag = NewTag {
            name: "monthly".to_string(),
            description: None,
        };
        let tag = app.tags.create(ctx, Origin::Api, tag).await;
        self.book(SplitInput {
            description: "Netflix plan".to_string(),
            category_id: Some(category.unwrap().id.parse().unwrap()),
            budget_id: Some(budget.unwrap().id.parse().unwrap()),
            tag_ids: vec![tag.unwrap().id.parse().unwrap()],
            ..split(1, source, &self.netflix, "10.99")
        })
        .await
    }

    async fn update(&self, position: i64, update: LineUpdate) -> Result<LineView, AppError> {
        let import = &self.draft.import.id;
        let statements = &self.test.app.statements;
        statements
            .update_line(&self.ctx, import, position, update)
            .await
    }

    async fn refer(&self, position: i64, split: &SplitView) -> Result<LineView, AppError> {
        self.update(position, like(split)).await
    }

    /// Commits and returns the split line 0 created.
    async fn commit(&self) -> SplitView {
        let (app, import) = (&self.test.app, &self.draft.import.id);
        let done = app.statements.commit(&self.ctx, Origin::Api, import).await;
        let id = done.unwrap().lines[0].created_group_id.clone().unwrap();
        let group = app.transactions.get(&self.ctx, id.parse().unwrap()).await;
        group.unwrap().splits[0].clone()
    }
}

fn like(split: &SplitView) -> LineUpdate {
    LineUpdate {
        reference_split_id: Some(Some(split.id.clone())),
        ..LineUpdate::default()
    }
}

#[tokio::test]
async fn a_line_takes_the_details_but_keeps_its_date_and_amount() {
    let f = fixture().await;
    // Paid with another account: the same payee still fits.
    let reference = f.subscription(&f.card).await;

    let line = f.refer(0, &reference).await.unwrap();
    assert_eq!(line.reference_description.as_deref(), Some("Netflix plan"));
    assert_eq!(line.counterparty_account_id.as_ref(), Some(&f.netflix.id));
    assert!(!line.use_proposal);

    let created = f.commit().await;
    assert_eq!(
        (
            created.date.as_str(),
            created.amount.as_str(),
            created.description.as_str()
        ),
        ("2026-11-20", "12.99", "Netflix plan")
    );
    assert_eq!(created.source_account_id, f.checking.id);
    assert_eq!(created.destination_account_id, f.netflix.id);
    assert_eq!(created.category_id, reference.category_id);
    assert_eq!(created.budget_id, reference.budget_id);
    assert_eq!(created.tag_ids, reference.tag_ids);
    assert!(created.notes.unwrap().contains("Bank: SDD NFLX 0042"));
}

#[tokio::test]
async fn a_changed_counterparty_wins_and_a_transfer_gets_no_budget() {
    let f = fixture().await;
    let reference = f.subscription(&f.checking).await;
    let update = LineUpdate {
        counterparty_account_id: Some(Some(f.card.id.clone())),
        ..like(&reference)
    };
    f.update(0, update).await.unwrap();

    let created = f.commit().await;
    assert_eq!(created.kind, "transfer");
    assert_eq!(created.destination_account_id, f.card.id);
    assert_eq!(created.budget_id, None);
    assert_eq!(created.category_id, reference.category_id);
}

#[tokio::test]
async fn an_archived_counterparty_is_not_taken() {
    let f = fixture().await;
    let reference = f.subscription(&f.checking).await;
    let archive = AccountUpdate {
        active: Some(false),
        ..AccountUpdate::default()
    };
    let accounts = &f.test.app.accounts;
    accounts
        .update(&f.ctx, Origin::Api, account_id(&f.netflix), archive)
        .await
        .unwrap();

    let line = f.refer(0, &reference).await.unwrap();
    assert_eq!(line.counterparty_account_id, None);
    let created = f.commit().await;
    assert_ne!(created.destination_account_id, f.netflix.id);
    assert_eq!(created.description, "Netflix plan");
}

#[tokio::test]
async fn only_a_transaction_that_fits_the_line_can_be_the_reference() {
    let f = fixture().await;
    let payment = f.subscription(&f.checking).await;
    let salary = account(&f.test, &f.ctx, "Employer", "revenue", None).await;
    let deposit = f.book(split(2, &salary, &f.checking, "5.00")).await;
    let savings = account(&f.test, &f.ctx, "Savings", "asset", None).await;
    let own = f.book(split(2, &savings, &f.checking, "7.00")).await;
    let elsewhere = f.book(split(2, &f.card, &savings, "7.00")).await;

    for (position, split) in [(0, &deposit), (1, &payment), (0, &own), (0, &elsewhere)] {
        let refused = f.refer(position, split).await;
        assert!(
            matches!(&refused, Err(AppError::Invalid { field, .. }) if field == "reference_split_id"),
            "{refused:?}"
        );
    }
    let line = f.refer(1, &deposit).await.unwrap();
    assert_eq!(line.counterparty_account_id, Some(salary.id));
    let line = f.refer(1, &own).await.unwrap();
    assert_eq!(line.counterparty_account_id, Some(savings.id));

    let other = other_household(&f.test).await;
    let from = account(&f.test, &other, "Theirs", "asset", None).await;
    let to = account(&f.test, &other, "Shop", "expense", None).await;
    let theirs = f
        .test
        .app
        .transactions
        .create(
            &other,
            Origin::Api,
            group(vec![split(1, &from, &to, "1.00")]),
        )
        .await
        .unwrap();
    assert!(f.refer(0, &theirs.splits[0]).await.is_err());
}

#[tokio::test]
async fn clearing_or_deleting_the_reference_books_the_bank_text() {
    let f = fixture().await;
    let reference = f.subscription(&f.checking).await;
    f.refer(0, &reference).await.unwrap();
    let clear = LineUpdate {
        reference_split_id: Some(None),
        ..LineUpdate::default()
    };
    let line = f.update(0, clear).await.unwrap();
    assert_eq!(
        (line.reference_split_id, line.reference_description),
        (None, None)
    );

    f.refer(0, &reference).await.unwrap();
    let mut conn = f.test.app.pool.acquire().await.unwrap();
    let group_id: String = sqlx::query_scalar("SELECT group_id FROM splits WHERE id = ?")
        .bind(&reference.id)
        .fetch_one(&mut *conn)
        .await
        .unwrap();
    drop(conn);
    let transactions = &f.test.app.transactions;
    transactions
        .delete(&f.ctx, Origin::Api, group_id.parse().unwrap())
        .await
        .unwrap();

    let created = f.commit().await;
    assert_eq!(created.description, "SDD NFLX 0042");
    assert_eq!(created.category_id, None);
}
