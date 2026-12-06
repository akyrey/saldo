#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

//! Checking an import again: the findings about existing transactions follow
//! what was created and linked since the upload.

mod common;

use std::collections::BTreeMap;

use common::*;
use saldo_app::accounts::AccountView;
use saldo_app::ctx::{HouseholdCtx, Origin};
use saldo_app::error::AppError;
use saldo_app::statements::parse::{AmountColumns, Mapping};
use saldo_app::statements::{ImportDetail, LineUpdate, ProfileInput, ProfileView, UploadInput};
use saldo_app::transactions::TransactionGroupView;

struct Fixture {
    test: TestApp,
    ctx: HouseholdCtx,
    checking: AccountView,
    shop: AccountView,
    profile: ProfileView,
}

async fn fixture() -> Fixture {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let checking = account(&test, &ctx, "Checking", "asset", None).await;
    let shop = account(&test, &ctx, "Shop", "expense", None).await;
    let names = |name: &str| vec![name.to_string()];
    let mut mapping = Mapping::mediobanca();
    mapping.date_column = names("Data");
    mapping.value_date_column = None;
    mapping.amount = AmountColumns::Signed {
        column: names("Importo"),
    };
    mapping.description_columns = vec![names("Descrizione")];
    mapping.currency_column = None;
    let input = ProfileInput {
        name: "Bank".to_string(),
        account_id: Some(checking.id.clone()),
        format: "csv".to_string(),
        mapping,
        part_accounts: BTreeMap::new(),
        transfer_rules: vec![],
    };
    let profile = test
        .app
        .statements
        .create_profile(&ctx, Origin::Api, input)
        .await
        .unwrap();
    Fixture {
        test,
        ctx,
        checking,
        shop,
        profile,
    }
}

async fn upload(f: &Fixture, body: &str) -> ImportDetail {
    let input = UploadInput {
        account_id: None,
        profile_id: f.profile.id.clone(),
        filename: "november.csv".to_string(),
        bytes: format!("Data;Descrizione;Importo\n{body}").into_bytes(),
    };
    f.test
        .app
        .statements
        .upload(&f.ctx, Origin::Api, input)
        .await
        .unwrap()
}

/// One group from checking to the shop, a split per amount.
async fn spend(f: &Fixture, day: u32, amounts: &[&str]) -> TransactionGroupView {
    let splits = amounts
        .iter()
        .map(|amount| split(day, &f.checking, &f.shop, amount))
        .collect();
    f.test
        .app
        .transactions
        .create(&f.ctx, Origin::Api, group(splits))
        .await
        .unwrap()
}

async fn set_line(f: &Fixture, import: &ImportDetail, action: &str, split_id: Option<&str>) {
    let update = LineUpdate {
        action: Some(action.to_string()),
        split_id: split_id.map(|id| Some(id.to_string())),
        ..LineUpdate::default()
    };
    f.test
        .app
        .statements
        .update_line(&f.ctx, &import.import.id, 0, update)
        .await
        .unwrap();
}

async fn commit(f: &Fixture, import: &ImportDetail) -> ImportDetail {
    f.test
        .app
        .statements
        .commit(&f.ctx, Origin::Api, &import.import.id)
        .await
        .unwrap()
}

/// `(kind, first split)` of every finding after checking again.
async fn recheck(f: &Fixture, import: &ImportDetail) -> Vec<(String, String)> {
    let view = f
        .test
        .app
        .statements
        .recheck(&f.ctx, Origin::Api, &import.import.id)
        .await
        .unwrap();
    // What it answers is also what is stored; the rest of the summary stays.
    let stored = f
        .test
        .app
        .statements
        .get(&f.ctx, &import.import.id)
        .await
        .unwrap();
    assert_eq!(stored.import.summary, view.summary);
    assert_eq!(view.summary["counts"], import.import.summary["counts"]);
    view.summary["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["kind"].as_str().unwrap().to_string(),
                finding["split_ids"][0].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn finding(kind: &str, group: &TransactionGroupView) -> (String, String) {
    (kind.to_string(), group.splits[0].id.clone())
}

/// The last line only widens the statement's range.
const ONE_LINE: &str = "10/11/2026;Bakery;-9,00\n30/11/2026;Other;-1,00\n";

#[tokio::test]
async fn a_transaction_linked_by_hand_is_no_longer_a_finding() {
    let f = fixture().await;
    let far = spend(&f, 20, &["9.00"]).await;
    let missing = spend(&f, 12, &["33.00"]).await;
    let import = upload(&f, ONE_LINE).await;
    assert_eq!(recheck(&f, &import).await.len(), 2);

    set_line(&f, &import, "link", Some(&far.splits[0].id)).await;
    let only_missing = vec![finding("not_on_statement", &missing)];
    assert_eq!(recheck(&f, &import).await, only_missing);
    commit(&f, &import).await;
    assert_eq!(recheck(&f, &import).await, only_missing);
}

#[tokio::test]
async fn transactions_the_commit_created_are_explained_and_their_copies_are_duplicates() {
    let f = fixture().await;
    let import = upload(&f, ONE_LINE).await;
    commit(&f, &import).await;
    assert_eq!(recheck(&f, &import).await, vec![]);
    let copy = spend(&f, 11, &["9.00"]).await;
    assert_eq!(
        recheck(&f, &import).await,
        vec![finding("duplicate_of", &copy)]
    );
    f.test
        .app
        .transactions
        .delete(&f.ctx, Origin::Api, copy.id.parse().unwrap())
        .await
        .unwrap();
    assert_eq!(recheck(&f, &import).await, vec![]);
}

#[tokio::test]
async fn a_linked_group_is_explained_as_a_whole() {
    let f = fixture().await;
    spend(&f, 10, &["4.00", "5.00"]).await;
    let import = upload(&f, ONE_LINE).await;
    assert_eq!(import.lines[0].action, "link");
    assert_eq!(recheck(&f, &import).await, vec![]);
    commit(&f, &import).await;
    assert_eq!(recheck(&f, &import).await, vec![]);
}

#[tokio::test]
async fn a_transaction_added_for_a_line_still_to_create_is_flagged_until_linked_or_skipped() {
    let f = fixture().await;
    let import = upload(&f, ONE_LINE).await;
    let typed = spend(&f, 10, &["9.00"]).await;
    assert_eq!(
        recheck(&f, &import).await,
        vec![finding("created_again", &typed)]
    );
    // Skipped: the line is on the statement and the transaction is there.
    set_line(&f, &import, "skip", None).await;
    assert_eq!(recheck(&f, &import).await, vec![]);
    set_line(&f, &import, "link", Some(&typed.splits[0].id)).await;
    assert_eq!(recheck(&f, &import).await, vec![]);
}

#[tokio::test]
async fn a_created_transaction_moved_out_of_the_period_still_settles_its_line() {
    let f = fixture().await;
    let import = upload(&f, ONE_LINE).await;
    let committed = commit(&f, &import).await;
    let id = committed.lines[0].created_group_id.clone().unwrap();
    let id = id.parse().unwrap();
    let view = f.test.app.transactions.get(&f.ctx, id).await.unwrap();
    let mut input = saldo_app::transactions::input_from_view(&view).unwrap();
    input.splits[0].date = "2026-06-01".parse().unwrap();
    f.test
        .app
        .transactions
        .replace(&f.ctx, Origin::Api, id, input)
        .await
        .unwrap();
    let typed = spend(&f, 10, &["9.00"]).await;
    assert_eq!(
        recheck(&f, &import).await,
        vec![finding("not_on_statement", &typed)]
    );
}

#[tokio::test]
async fn a_discarded_or_foreign_import_is_refused() {
    let f = fixture().await;
    let import = upload(&f, ONE_LINE).await;
    let id = &import.import.id;
    let statements = &f.test.app.statements;
    let stranger = HouseholdCtx {
        household_id: "018f0000-0000-7000-8000-000000000001".parse().unwrap(),
        ..f.ctx
    };
    assert!(matches!(
        statements.recheck(&stranger, Origin::Api, id).await,
        Err(AppError::NotFound)
    ));
    statements.discard(&f.ctx, Origin::Api, id).await.unwrap();
    assert!(matches!(
        statements.recheck(&f.ctx, Origin::Api, id).await,
        Err(AppError::Conflict(_))
    ));
}

#[tokio::test]
async fn an_overlapping_file_does_not_question_the_other_splits_of_an_imported_line() {
    let f = fixture().await;
    spend(&f, 10, &["4.00", "5.00"]).await;
    let first = upload(&f, ONE_LINE).await;
    commit(&f, &first).await;
    // The same days without the 9.00 line, and a 5.00 one that is not a part of it.
    let second = upload(&f, "09/11/2026;Other shop;-5,00\n12/11/2026;Bar;-2,00\n").await;
    assert_eq!(second.lines[0].status, "new");
    assert_eq!(second.import.summary["findings"], serde_json::json!([]));
}

#[tokio::test]
async fn a_split_linked_on_its_own_leaves_the_rest_of_its_group_open() {
    let f = fixture().await;
    let both = spend(&f, 10, &["4.00", "5.00"]).await;
    let first = upload(&f, "10/11/2026;Part one;-4,00\n").await;
    assert_eq!(first.lines[0].split_id, Some(both.splits[0].id.clone()));
    commit(&f, &first).await;
    let second = upload(&f, "11/11/2026;Part two;-5,00\n").await;
    assert_eq!(second.lines[0].status, "possible_match");
    assert_eq!(second.lines[0].split_id, Some(both.splits[1].id.clone()));
}
