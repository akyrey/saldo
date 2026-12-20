#![allow(clippy::unwrap_used)] // helpers below are test code that clippy does not see as tests

//! Bulk edit (Phase 14): one change on many groups, or deleting many, all or
//! nothing, each group with its own event.

mod common;

use common::*;
use saldo_app::budgets::NewBudget;
use saldo_app::categories::NewCategory;
use saldo_app::ctx::{HouseholdCtx, Origin};
use saldo_app::error::AppError;
use saldo_app::tags::NewTag;
use saldo_app::transactions::{BulkUpdate, MAX_BULK_GROUPS, TransactionGroupView};
use saldo_core::{BudgetId, CategoryId, GroupId, TagId};

struct Seed {
    /// A withdrawal, a deposit and a transfer, in that order.
    groups: Vec<TransactionGroupView>,
    category: CategoryId,
    budget: BudgetId,
    tag: TagId,
}

async fn seed(test: &TestApp, ctx: &HouseholdCtx) -> Seed {
    let checking = account(test, ctx, "Checking", "asset", None).await;
    let savings = account(test, ctx, "Savings", "asset", None).await;
    let food = account(test, ctx, "Food", "expense", None).await;
    let salary = account(test, ctx, "Salary", "revenue", None).await;
    let mut groups = Vec::new();
    for input in [
        split(1, &checking, &food, "12.50"),
        split(2, &salary, &checking, "2000"),
        split(3, &checking, &savings, "100"),
    ] {
        let view = test
            .app
            .transactions
            .create(ctx, Origin::Api, group(vec![input]))
            .await
            .unwrap();
        groups.push(view);
    }
    let category = test
        .app
        .categories
        .create(
            ctx,
            Origin::Api,
            NewCategory {
                name: "Household".into(),
                notes: None,
                color: None,
            },
        )
        .await
        .unwrap();
    let budget = test
        .app
        .budgets
        .create(
            ctx,
            Origin::Api,
            NewBudget {
                name: "Monthly".into(),
                ..NewBudget::default()
            },
        )
        .await
        .unwrap();
    let tag = test
        .app
        .tags
        .create(
            ctx,
            Origin::Api,
            NewTag {
                name: "holiday".into(),
                description: None,
            },
        )
        .await
        .unwrap();
    Seed {
        groups,
        category: category.id.parse().unwrap(),
        budget: budget.id.parse().unwrap(),
        tag: tag.id.parse().unwrap(),
    }
}

fn ids(groups: &[TransactionGroupView]) -> Vec<GroupId> {
    groups.iter().map(|g| g.id.parse().unwrap()).collect()
}

fn invalid_field<T: std::fmt::Debug>(result: Result<T, AppError>) -> String {
    match result {
        Err(AppError::Invalid { field, .. }) => field,
        other => panic!("expected an invalid field, got {other:?}"),
    }
}

async fn reload(test: &TestApp, ctx: &HouseholdCtx, id: &str) -> TransactionGroupView {
    test.app
        .transactions
        .get(ctx, id.parse().unwrap())
        .await
        .unwrap()
}

#[tokio::test]
async fn sets_a_category_on_every_split_with_one_event_per_group() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let seed = seed(&test, &ctx).await;
    let before = events(&test, &ctx).await.len();

    let result = test
        .app
        .transactions
        .bulk_update(
            &ctx,
            Origin::Api,
            BulkUpdate {
                group_ids: ids(&seed.groups),
                category: Some(Some(seed.category)),
                ..BulkUpdate::default()
            },
        )
        .await
        .unwrap();

    assert_eq!(result.updated.len(), 3);
    assert_eq!(result.unchanged, 0);
    let category = seed.category.to_string();
    for group in &result.updated {
        assert_eq!(group.splits[0].category_id.as_deref(), Some(&*category));
    }
    let new_events = &events(&test, &ctx).await[before..];
    assert_eq!(new_events.len(), 3);
    assert!(
        new_events
            .iter()
            .all(|e| e.event_type == "transaction.updated")
    );
}

#[tokio::test]
async fn clears_a_category_and_skips_groups_already_matching() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let seed = seed(&test, &ctx).await;
    let service = &test.app.transactions;
    let first = ids(&seed.groups[..1]);
    service
        .bulk_update(
            &ctx,
            Origin::Api,
            BulkUpdate {
                group_ids: first,
                category: Some(Some(seed.category)),
                ..BulkUpdate::default()
            },
        )
        .await
        .unwrap();
    let before = events(&test, &ctx).await.len();

    let result = service
        .bulk_update(
            &ctx,
            Origin::Api,
            BulkUpdate {
                group_ids: ids(&seed.groups),
                category: Some(None),
                ..BulkUpdate::default()
            },
        )
        .await
        .unwrap();

    assert_eq!(result.updated.len(), 1, "only the categorised one changed");
    assert_eq!(result.unchanged, 2);
    assert_eq!(result.updated[0].splits[0].category_id, None);
    assert_eq!(events(&test, &ctx).await.len(), before + 1);
}

#[tokio::test]
async fn budgets_go_on_withdrawals_and_deposits_only() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let seed = seed(&test, &ctx).await;

    let result = test
        .app
        .transactions
        .bulk_update(
            &ctx,
            Origin::Api,
            BulkUpdate {
                group_ids: ids(&seed.groups),
                budget: Some(Some(seed.budget)),
                ..BulkUpdate::default()
            },
        )
        .await
        .unwrap();

    assert_eq!(result.updated.len(), 2);
    assert_eq!(result.unchanged, 1, "the transfer is left alone");
    let withdrawal = reload(&test, &ctx, &seed.groups[0].id).await;
    assert_eq!(
        withdrawal.splits[0].budget_id,
        Some(seed.budget.to_string())
    );
    let deposit = reload(&test, &ctx, &seed.groups[1].id).await;
    assert_eq!(deposit.splits[0].budget_id, Some(seed.budget.to_string()));
    let transfer = reload(&test, &ctx, &seed.groups[2].id).await;
    assert_eq!(transfer.splits[0].budget_id, None);
}

#[tokio::test]
async fn adds_and_removes_tags() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let seed = seed(&test, &ctx).await;
    let service = &test.app.transactions;
    let all = ids(&seed.groups);

    let added = service
        .bulk_update(
            &ctx,
            Origin::Api,
            BulkUpdate {
                group_ids: all.clone(),
                add_tags: vec![seed.tag],
                ..BulkUpdate::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(added.updated.len(), 3);
    let tag = seed.tag.to_string();
    assert!(added.updated.iter().all(|g| g.splits[0].tag_ids == [&*tag]));

    let again = service
        .bulk_update(
            &ctx,
            Origin::Api,
            BulkUpdate {
                group_ids: all.clone(),
                add_tags: vec![seed.tag],
                ..BulkUpdate::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(again.unchanged, 3, "a tag already there is not added twice");

    let removed = service
        .bulk_update(
            &ctx,
            Origin::Api,
            BulkUpdate {
                group_ids: all,
                remove_tags: vec![seed.tag],
                ..BulkUpdate::default()
            },
        )
        .await
        .unwrap();
    assert!(
        removed
            .updated
            .iter()
            .all(|g| g.splits[0].tag_ids.is_empty())
    );
}

#[tokio::test]
async fn one_failing_group_rolls_back_every_change() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let seed = seed(&test, &ctx).await;
    let mut group_ids = ids(&seed.groups);
    group_ids.push(GroupId(uuid::Uuid::from_u128(42)));
    let before = events(&test, &ctx).await.len();

    let result = test
        .app
        .transactions
        .bulk_update(
            &ctx,
            Origin::Api,
            BulkUpdate {
                group_ids,
                category: Some(Some(seed.category)),
                ..BulkUpdate::default()
            },
        )
        .await;

    assert!(matches!(result, Err(AppError::NotFound)));
    let first = reload(&test, &ctx, &seed.groups[0].id).await;
    assert_eq!(first.splits[0].category_id, None, "rolled back");
    assert_eq!(events(&test, &ctx).await.len(), before);
}

#[tokio::test]
async fn groups_on_archived_accounts_are_still_changed() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let seed = seed(&test, &ctx).await;
    // A bulk edit never changes accounts, so rule 8 (active accounts) does
    // not stop it from fixing old groups on an archived account.
    let food_id = seed.groups[0].splits[0].destination_account_id.clone();
    test.app
        .accounts
        .update(
            &ctx,
            Origin::Api,
            food_id.parse().unwrap(),
            saldo_app::accounts::AccountUpdate {
                active: Some(false),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    let result = test
        .app
        .transactions
        .bulk_update(
            &ctx,
            Origin::Api,
            BulkUpdate {
                group_ids: ids(&seed.groups[1..])
                    .into_iter()
                    .chain(ids(&seed.groups[..1]))
                    .collect(),
                category: Some(Some(seed.category)),
                ..BulkUpdate::default()
            },
        )
        .await
        .unwrap();

    assert_eq!(result.updated.len(), 3);
    let category = seed.category.to_string();
    let withdrawal = reload(&test, &ctx, &seed.groups[0].id).await;
    assert_eq!(withdrawal.splits[0].category_id, Some(category));
}

#[tokio::test]
async fn checks_the_request() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let seed = seed(&test, &ctx).await;
    let service = &test.app.transactions;
    let one = ids(&seed.groups[..1]);
    let category = |group_ids: Vec<GroupId>| BulkUpdate {
        group_ids,
        category: Some(Some(seed.category)),
        ..BulkUpdate::default()
    };

    let empty = service
        .bulk_update(&ctx, Origin::Api, category(vec![]))
        .await;
    assert_eq!(invalid_field(empty), "group_ids");
    let too_many = vec![one[0]; MAX_BULK_GROUPS + 1];
    let many = service
        .bulk_update(&ctx, Origin::Api, category(too_many))
        .await;
    assert_eq!(invalid_field(many), "group_ids");
    let twice = vec![one[0], ids(&seed.groups)[1], one[0]];
    let repeated = service
        .bulk_update(&ctx, Origin::Api, category(twice))
        .await;
    assert_eq!(invalid_field(repeated), "group_ids[2]");

    let nothing = BulkUpdate {
        group_ids: one.clone(),
        ..BulkUpdate::default()
    };
    let no_change = service.bulk_update(&ctx, Origin::Api, nothing).await;
    assert_eq!(invalid_field(no_change), "changes");

    let both = BulkUpdate {
        group_ids: one.clone(),
        add_tags: vec![seed.tag],
        remove_tags: vec![seed.tag],
        ..BulkUpdate::default()
    };
    let conflicting = service.bulk_update(&ctx, Origin::Api, both).await;
    assert_eq!(invalid_field(conflicting), "remove_tag_ids[0]");

    let unknown = uuid::Uuid::from_u128(7);
    let cases = [
        (
            BulkUpdate {
                category: Some(Some(CategoryId(unknown))),
                ..BulkUpdate::default()
            },
            "category_id",
        ),
        (
            BulkUpdate {
                budget: Some(Some(BudgetId(unknown))),
                ..BulkUpdate::default()
            },
            "budget_id",
        ),
        (
            BulkUpdate {
                add_tags: vec![seed.tag, TagId(unknown)],
                ..BulkUpdate::default()
            },
            "add_tag_ids[1]",
        ),
    ];
    for (update, field) in cases {
        let update = BulkUpdate {
            group_ids: one.clone(),
            ..update
        };
        let result = service.bulk_update(&ctx, Origin::Api, update).await;
        assert_eq!(invalid_field(result), field);
    }
}

#[tokio::test]
async fn another_households_group_is_not_found() {
    let (test, setup) = with_household().await;
    let seed = seed(&test, &setup.ctx).await;
    let other = other_household(&test).await;

    let update = test
        .app
        .transactions
        .bulk_update(
            &other,
            Origin::Api,
            BulkUpdate {
                group_ids: ids(&seed.groups),
                remove_tags: vec![seed.tag],
                ..BulkUpdate::default()
            },
        )
        .await;
    assert!(matches!(update, Err(AppError::NotFound)));
    let delete = test
        .app
        .transactions
        .bulk_delete(&other, Origin::Api, &ids(&seed.groups))
        .await;
    assert!(matches!(delete, Err(AppError::NotFound)));
}

#[tokio::test]
async fn deletes_many_groups_or_none() {
    let (test, setup) = with_household().await;
    let ctx = setup.ctx;
    let seed = seed(&test, &ctx).await;
    let service = &test.app.transactions;

    let mut with_unknown = ids(&seed.groups[..2]);
    with_unknown.push(GroupId(uuid::Uuid::from_u128(42)));
    let failed = service.bulk_delete(&ctx, Origin::Api, &with_unknown).await;
    assert!(matches!(failed, Err(AppError::NotFound)));
    assert_eq!(count(&test, "transaction_groups").await, 3, "rolled back");

    let deleted = service
        .bulk_delete(&ctx, Origin::Api, &ids(&seed.groups[..2]))
        .await
        .unwrap();
    assert_eq!(deleted, 2);
    assert_eq!(count(&test, "transaction_groups").await, 1);
    let types: Vec<_> = events(&test, &ctx)
        .await
        .into_iter()
        .rev()
        .take(2)
        .map(|e| e.event_type)
        .collect();
    assert_eq!(types, ["transaction.deleted", "transaction.deleted"]);

    let empty = service.bulk_delete(&ctx, Origin::Api, &[]).await;
    assert_eq!(invalid_field(empty), "group_ids");
}
