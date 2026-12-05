//! Merging categories: every reference moves to the target, the source goes.

#![allow(clippy::unwrap_used)] // test helpers outside #[test] functions

mod common;

use common::*;
use saldo_app::categories::{CategoryMerge, CategoryView, NewCategory};
use saldo_app::ctx::{HouseholdCtx, Origin};
use saldo_app::error::AppError;
use saldo_app::recurrences::{RecurrenceInput, RepetitionInput, TemplateSplitInput};
use saldo_app::templates::{NewTemplate, TemplateSplitInput as TemplatePart};
use saldo_core::CategoryId;
use uuid::Uuid;

async fn category(
    test: &TestApp,
    ctx: &HouseholdCtx,
    name: &str,
    notes: Option<&str>,
    color: Option<&str>,
) -> CategoryView {
    let input = NewCategory {
        name: name.into(),
        notes: notes.map(Into::into),
        color: color.map(Into::into),
    };
    test.app
        .categories
        .create(ctx, Origin::Api, input)
        .await
        .unwrap()
}

fn id(category: &str) -> CategoryId {
    category.parse().unwrap()
}

async fn exec(test: &TestApp, sql: &str, binds: &[&str]) {
    let mut query = sqlx::query(sqlx::AssertSqlSafe(sql.to_string()));
    for value in binds {
        query = query.bind(*value);
    }
    query.execute(&test.app.pool).await.unwrap();
}

async fn text(test: &TestApp, sql: &str) -> String {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string()))
        .fetch_one(&test.app.pool)
        .await
        .unwrap()
}

async fn categorised_split(test: &TestApp, ctx: &HouseholdCtx, category: &str) -> String {
    let bank = account(test, ctx, "Bank", "asset", None).await;
    let shop = account(test, ctx, "Shop", "expense", None).await;
    let mut input = split(1, &bank, &shop, "5.00");
    input.category_id = Some(id(category));
    let group = test
        .app
        .transactions
        .create(ctx, Origin::Api, group(vec![input]))
        .await
        .unwrap();
    group.splits[0].id.clone()
}

async fn recurrence_with(test: &TestApp, ctx: &HouseholdCtx, category: &str) {
    let bank = account(test, ctx, "Checking", "asset", None).await;
    let landlord = account(test, ctx, "Landlord", "expense", None).await;
    let input = RecurrenceInput {
        title: "Rent".into(),
        description: None,
        first_date: date(1),
        repeat_until: None,
        max_occurrences: None,
        apply_rules: None,
        active: None,
        notes: None,
        repetitions: vec![RepetitionInput {
            kind: "monthly".into(),
            moment: "1".into(),
            skip: 0,
            weekend_policy: None,
        }],
        splits: vec![TemplateSplitInput {
            description: "Rent".into(),
            source_id: account_id(&bank),
            destination_id: account_id(&landlord),
            amount: "800.00".into(),
            currency: None,
            foreign_amount: None,
            foreign_currency: None,
            category_id: Some(id(category)),
            budget_id: None,
            bill_id: None,
            piggy_bank_id: None,
            tag_ids: vec![],
        }],
    };
    test.app
        .recurrences
        .create(ctx, Origin::Api, input)
        .await
        .unwrap();
}

async fn template_with(test: &TestApp, ctx: &HouseholdCtx, category: &str) {
    let input = NewTemplate {
        name: "Groceries".into(),
        kind: "withdrawal".into(),
        splits: vec![TemplatePart {
            category_id: Some(id(category)),
            ..TemplatePart::default()
        }],
        ..NewTemplate::default()
    };
    test.app
        .templates
        .create(ctx, Origin::Api, input)
        .await
        .unwrap();
}

/// A rule `category_is <c>` → `set_category <c>`, a saved view filtering on
/// it and a Firefly reference to it, all inserted directly.
async fn other_references(test: &TestApp, ctx: &HouseholdCtx, category: &str) {
    let h = ctx.household_id.to_string();
    exec(test, "INSERT INTO rule_groups (id, household_id, title, created_at, updated_at) VALUES ('g', ?, 'G', 't', 't')", &[&h]).await;
    exec(test, "INSERT INTO rules (id, household_id, rule_group_id, title, trigger_on, created_at, updated_at) VALUES ('r', ?, 'g', 'R', 'create', 't', 't')", &[&h]).await;
    exec(test, "INSERT INTO rule_triggers (id, rule_id, position, kind, value) VALUES ('rt', 'r', 0, 'category_is', ?)", &[category]).await;
    exec(test, "INSERT INTO rule_actions (id, rule_id, position, kind, value) VALUES ('ra', 'r', 0, 'set_category', ?)", &[category]).await;
    exec(test, "INSERT INTO saved_views (id, household_id, name, page, filters, sort_order, created_at, updated_at) VALUES ('v', ?, 'Food', 'transactions', json_object('category_id', ?, 'q', 'x'), 0, 't', 't')", &[&h, category]).await;
    exec(test, "INSERT INTO external_refs (household_id, source, entity_type, external_id, local_id, updated_at) VALUES (?, 'firefly-iii', 'category', '7', ?, 't')", &[&h, category]).await;
}

#[tokio::test]
async fn merging_moves_every_reference_to_the_target_and_deletes_the_source() {
    let (test, setup) = with_household().await;
    let ctx = &setup.ctx;
    let target = category(&test, ctx, "Food", None, None).await;
    let source = category(&test, ctx, "Groceries", Some("supermarket"), Some("green")).await;
    let split_id = categorised_split(&test, ctx, &source.id).await;
    recurrence_with(&test, ctx, &source.id).await;
    template_with(&test, ctx, &source.id).await;
    other_references(&test, ctx, &source.id).await;

    let merged = test
        .app
        .categories
        .merge(
            ctx,
            Origin::Api,
            CategoryMerge {
                into: id(&target.id),
                sources: vec![id(&source.id)],
            },
        )
        .await
        .unwrap();

    assert_eq!(merged.splits_moved, 1);
    let kept = &merged.category;
    assert_eq!(
        (
            kept.name.as_str(),
            kept.notes.as_deref(),
            kept.color.as_deref()
        ),
        ("Food", Some("supermarket"), Some("green")),
        "the target keeps its name and takes the notes and colour it lacked"
    );
    assert!(matches!(
        test.app.categories.get(ctx, id(&source.id)).await,
        Err(AppError::NotFound)
    ));
    let on_split = format!("SELECT category_id FROM splits WHERE id = '{split_id}'");
    for sql in [
        on_split.as_str(),
        "SELECT category_id FROM recurrence_splits",
        "SELECT json_extract(splits, '$[0].category_id') FROM transaction_templates",
        "SELECT value FROM rule_triggers",
        "SELECT value FROM rule_actions",
        "SELECT json_extract(filters, '$.category_id') FROM saved_views",
        "SELECT local_id FROM external_refs",
    ] {
        assert_eq!(text(&test, sql).await, target.id, "{sql}");
    }
    assert_eq!(
        text(
            &test,
            "SELECT json_extract(filters, '$.q') FROM saved_views"
        )
        .await,
        "x",
        "other filters stay"
    );

    let event = last_event(&test, ctx).await;
    assert_eq!(event.event_type, "category.merged");
    assert_eq!(event.entity_id, source.id);
    assert_eq!(
        event.payload["data"]["into"]["id"],
        serde_json::json!(target.id)
    );
    assert_eq!(event.payload["data"]["splits"], serde_json::json!(1));
}

#[tokio::test]
async fn the_target_keeps_its_own_notes_and_colour() {
    let (test, setup) = with_household().await;
    let ctx = &setup.ctx;
    let target = category(&test, ctx, "Food", Some("meals"), Some("red")).await;
    let first = category(&test, ctx, "Groceries", Some("shop"), Some("green")).await;
    let second = category(&test, ctx, "Snacks", None, None).await;

    let merged = test
        .app
        .categories
        .merge(
            ctx,
            Origin::Api,
            CategoryMerge {
                into: id(&target.id),
                sources: vec![id(&first.id), id(&second.id)],
            },
        )
        .await
        .unwrap();

    assert_eq!(merged.category.notes.as_deref(), Some("meals"));
    assert_eq!(merged.category.color.as_deref(), Some("red"));
    assert_eq!(merged.splits_moved, 0);
    assert_eq!(count(&test, "categories").await, 1);
}

#[tokio::test]
async fn a_failed_merge_changes_nothing() {
    let (test, setup) = with_household().await;
    let ctx = &setup.ctx;
    let food = category(&test, ctx, "Food", None, None).await;
    let groceries = category(&test, ctx, "Groceries", None, None).await;
    let unknown = CategoryId(Uuid::now_v7());
    let merge = |into: CategoryId, sources: Vec<CategoryId>| CategoryMerge { into, sources };

    for input in [
        merge(id(&food.id), vec![id(&groceries.id), unknown]),
        merge(unknown, vec![id(&groceries.id)]),
    ] {
        let result = test.app.categories.merge(ctx, Origin::Api, input).await;
        assert!(matches!(result, Err(AppError::NotFound)), "{result:?}");
    }
    for input in [
        merge(id(&food.id), vec![]),
        merge(id(&food.id), vec![id(&food.id)]),
    ] {
        let result = test.app.categories.merge(ctx, Origin::Api, input).await;
        assert!(
            matches!(&result, Err(AppError::Invalid { field, .. }) if field == "sources"),
            "{result:?}"
        );
    }
    assert_eq!(count(&test, "categories").await, 2);
}

#[tokio::test]
async fn another_households_categories_cannot_be_merged() {
    let (test, setup) = with_household().await;
    let other = other_household(&test).await;
    let mine = category(&test, &setup.ctx, "Food", None, None).await;
    let theirs = category(&test, &other, "Food", None, None).await;
    for (into, source) in [(&mine.id, &theirs.id), (&theirs.id, &mine.id)] {
        let result = test
            .app
            .categories
            .merge(
                &setup.ctx,
                Origin::Api,
                CategoryMerge {
                    into: id(into),
                    sources: vec![id(source)],
                },
            )
            .await;
        assert!(matches!(result, Err(AppError::NotFound)), "{result:?}");
    }
    assert_eq!(count(&test, "categories").await, 2);
}
