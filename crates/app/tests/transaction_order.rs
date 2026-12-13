#![allow(clippy::unwrap_used)]

//! The transaction list's order comes from each group's stored latest split
//! date, kept by triggers; pages say whether more follow instead of counting.

mod common;

use common::*;
use saldo_app::accounts::AccountView;
use saldo_app::ctx::{HouseholdCtx, Origin};
use saldo_app::page::PageRequest;
use saldo_app::transactions::{TransactionFilter, TransactionGroupView, input_from_view};

struct Ledger {
    test: TestApp,
    ctx: HouseholdCtx,
    checking: AccountView,
    shop: AccountView,
}

async fn ledger() -> Ledger {
    let (test, setup) = with_household().await;
    let checking = account(&test, &setup.ctx, "Checking", "asset", None).await;
    let shop = account(&test, &setup.ctx, "Shop", "expense", None).await;
    Ledger {
        test,
        ctx: setup.ctx,
        checking,
        shop,
    }
}

impl Ledger {
    async fn create(&self, title: &str, days: &[u32]) -> TransactionGroupView {
        let splits = days
            .iter()
            .map(|day| split(*day, &self.checking, &self.shop, "1.00"))
            .collect();
        let mut input = group(splits);
        input.title = Some(title.to_string());
        self.test
            .app
            .transactions
            .create(&self.ctx, Origin::Api, input)
            .await
            .unwrap()
    }

    /// Titles of one page, newest first, and whether more pages follow.
    async fn titles(&self, page: u32, per_page: u32) -> (Vec<String>, bool) {
        let request = PageRequest::new(Some(page), Some(per_page)).unwrap();
        let filter = TransactionFilter::default();
        let slice = self
            .test
            .app
            .transactions
            .list(&self.ctx, &filter, request)
            .await
            .unwrap();
        let titles = slice
            .items
            .iter()
            .map(|g| g.title.clone().unwrap())
            .collect();
        (titles, slice.has_more)
    }

    async fn order(&self) -> Vec<String> {
        self.titles(1, 50).await.0
    }
}

#[tokio::test]
async fn list_follows_the_latest_split_date_as_splits_change() {
    let ledger = ledger().await;
    let a = ledger.create("A", &[3, 5]).await;
    ledger.create("B", &[4]).await;
    assert_eq!(ledger.order().await, ["A", "B"]);

    // Dropping A's split of the 5th leaves its latest date on the 3rd.
    let mut input = input_from_view(&a).unwrap();
    input.splits.truncate(1);
    let id = a.id.parse().unwrap();
    let transactions = &ledger.test.app.transactions;
    transactions
        .replace(&ledger.ctx, Origin::Api, id, input.clone())
        .await
        .unwrap();
    assert_eq!(ledger.order().await, ["B", "A"]);

    // Moving the remaining split to the 9th brings A back on top.
    input.splits[0].date = date(9);
    transactions
        .replace(&ledger.ctx, Origin::Api, id, input)
        .await
        .unwrap();
    assert_eq!(ledger.order().await, ["A", "B"]);

    transactions
        .delete(&ledger.ctx, Origin::Api, id)
        .await
        .unwrap();
    assert_eq!(ledger.order().await, ["B"]);
}

#[tokio::test]
async fn pages_say_whether_more_follow() {
    let ledger = ledger().await;
    for (title, day) in [("A", 1), ("B", 2), ("C", 3)] {
        ledger.create(title, &[day]).await;
    }
    let first = ledger.titles(1, 2).await;
    let second = ledger.titles(2, 2).await;
    let exact = ledger.titles(1, 3).await;
    assert_eq!(first, (vec!["C".to_string(), "B".to_string()], true));
    assert_eq!(second, (vec!["A".to_string()], false));
    assert!(!exact.1, "a full last page has nothing after it");
}

#[tokio::test]
async fn date_filter_matches_a_group_by_any_split() {
    let ledger = ledger().await;
    ledger.create("Old", &[1]).await;
    ledger.create("Spans", &[2, 8]).await;
    ledger.create("Early split", &[6, 12]).await;
    ledger.create("New", &[10]).await;
    let filter = TransactionFilter {
        from: Some(date(5)),
        to: Some(date(9)),
        ..TransactionFilter::default()
    };
    let transactions = &ledger.test.app.transactions;
    let page = transactions
        .list(&ledger.ctx, &filter, PageRequest::default())
        .await
        .unwrap();
    let titles: Vec<_> = page
        .items
        .iter()
        .map(|g| g.title.clone().unwrap())
        .collect();
    assert_eq!(titles, ["Early split", "Spans"]);
    assert_eq!(transactions.count(&ledger.ctx, &filter).await.unwrap(), 2);
    let all = TransactionFilter::default();
    assert_eq!(transactions.count(&ledger.ctx, &all).await.unwrap(), 4);
}
