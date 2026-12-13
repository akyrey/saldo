//! Quick capture (Phase 15): one line typed on the phone, or a Shortcut's
//! amount and merchant, becomes a transaction. The line is read by
//! [`saldo_core::capture`]; this module finds the account and the payee and
//! copies category, budget, tags and description from an earlier payment.

mod history;
mod resolve;

use chrono::NaiveDate;
use saldo_core::{AccountId, BudgetId, CategoryId, TagId};
use serde::Serialize;
use serde_json::{Map, Value};
use sqlx::SqlitePool;

use crate::accounts::{AccountService, NewAccount};
use crate::attachments::{AttachmentService, NewAttachment};
use crate::clock::SharedClock;
use crate::ctx::{HouseholdCtx, Origin};
use crate::error::{AppError, parse_stored};
use crate::identity::today_in;
use crate::transactions::{SplitInput, TransactionGroupView, TransactionInput, TransactionService};

/// The value of `meta.captured` on captured splits.
pub const CAPTURED_META: &str = "quick_capture";

/// What the phone sends: a line of `text`, or an `amount` and a `payee`
/// (a Wallet automation's amount and merchant).
#[derive(Debug, Clone, Default)]
pub struct CaptureRequest {
    pub text: Option<String>,
    pub amount: Option<String>,
    pub payee: Option<String>,
    /// An account's name, or part of it (a Wallet card name).
    pub account: Option<String>,
    pub account_id: Option<AccountId>,
    /// Overrides a date in the text (default today).
    pub date: Option<NaiveDate>,
}

/// Changes to the proposal before saving, from the quick-add screen.
#[derive(Debug, Clone, Default)]
pub struct CaptureOverrides {
    pub category_id: Option<CategoryId>,
    pub budget_id: Option<BudgetId>,
    /// Replaces the proposed tags; `Some` of an empty list books none.
    pub tag_ids: Option<Vec<TagId>>,
    pub description: Option<String>,
}

/// A photo of the receipt, attached to the new transaction.
#[derive(Debug, Clone)]
pub struct CapturePhoto {
    pub filename: String,
    pub mime_type: String,
    pub bytes: Vec<u8>,
}

/// An account, category, budget or tag by ID and name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct NamedRef {
    pub id: String,
    pub name: String,
}

/// The payee (or payer, for income); `id` is `None` when saving would
/// create it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct PayeeRef {
    pub id: Option<String>,
    pub name: String,
}

/// What saving would book.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct CaptureProposal {
    /// `withdrawal` or `deposit`.
    pub kind: String,
    pub date: String,
    /// A decimal string in `currency`.
    pub amount: String,
    pub currency: String,
    /// The household's own account the money leaves (or reaches).
    pub account: NamedRef,
    pub payee: PayeeRef,
    pub category: Option<NamedRef>,
    pub budget: Option<NamedRef>,
    pub tags: Vec<NamedRef>,
    pub description: String,
}

#[derive(Clone)]
pub struct CaptureService {
    pool: SqlitePool,
    clock: SharedClock,
    accounts: AccountService,
    transactions: TransactionService,
    attachments: AttachmentService,
}

impl CaptureService {
    pub fn new(
        pool: SqlitePool,
        clock: SharedClock,
        accounts: AccountService,
        transactions: TransactionService,
        attachments: AttachmentService,
    ) -> Self {
        Self {
            pool,
            clock,
            accounts,
            transactions,
            attachments,
        }
    }

    /// What [`Self::capture`] would book, without saving anything.
    pub async fn preview(
        &self,
        ctx: &HouseholdCtx,
        request: &CaptureRequest,
    ) -> Result<CaptureProposal, AppError> {
        let mut conn = self.pool.acquire().await?;
        let today = today_in(&mut conn, ctx, &*self.clock).await?;
        resolve::propose(&mut conn, ctx, request, today).await
    }

    /// Books the proposal (with `overrides`), creating the payee if it is
    /// new and attaching `photo` to the first split, in one database
    /// transaction. Rules run as for any new transaction.
    pub async fn capture(
        &self,
        ctx: &HouseholdCtx,
        origin: Origin,
        request: &CaptureRequest,
        overrides: CaptureOverrides,
        photo: Option<CapturePhoto>,
    ) -> Result<TransactionGroupView, AppError> {
        let mut tx = crate::db::begin(&self.pool).await?;
        let today = today_in(&mut tx, ctx, &*self.clock).await?;
        let proposal = resolve::propose(&mut tx, ctx, request, today).await?;
        let payee_id = match &proposal.payee.id {
            Some(id) => id.clone(),
            None => {
                let new = NewAccount {
                    name: proposal.payee.name.clone(),
                    account_type: payee_type(&proposal.kind).to_string(),
                    currency: Some(proposal.currency.clone()),
                    ..NewAccount::default()
                };
                self.accounts.create_in(&mut tx, ctx, origin, new).await?.id
            }
        };
        let split = split_input(&proposal, &payee_id, overrides)?;
        let input = TransactionInput {
            title: None,
            splits: vec![split],
            allow_inactive_accounts: false,
        };
        let input = crate::vouchers::expand(&mut tx, ctx, input).await?;
        let view = self
            .transactions
            .create_in(&mut tx, ctx, origin, input)
            .await?;
        if let (Some(photo), Some(first)) = (photo, view.splits.first()) {
            let attachment = NewAttachment {
                attachable_type: "split".to_string(),
                attachable_id: first.id.clone(),
                filename: photo.filename,
                title: None,
                notes: None,
                mime_type: photo.mime_type,
                bytes: photo.bytes,
            };
            self.attachments
                .upload_in(&mut tx, ctx, origin, attachment)
                .await?;
        }
        tx.commit().await?;
        Ok(view)
    }
}

fn payee_type(kind: &str) -> &'static str {
    if kind == "deposit" {
        "revenue"
    } else {
        "expense"
    }
}

fn split_input(
    proposal: &CaptureProposal,
    payee_id: &str,
    overrides: CaptureOverrides,
) -> Result<SplitInput, AppError> {
    let account: AccountId = parse_stored(&proposal.account.id)?;
    let payee: AccountId = parse_stored(payee_id)?;
    let (source_id, destination_id) = if proposal.kind == "deposit" {
        (payee, account)
    } else {
        (account, payee)
    };
    let category_id = match overrides.category_id {
        Some(id) => Some(id),
        None => proposal
            .category
            .as_ref()
            .map(|c| parse_stored(&c.id))
            .transpose()?,
    };
    let budget_id = match overrides.budget_id {
        Some(id) => Some(id),
        None => proposal
            .budget
            .as_ref()
            .map(|b| parse_stored(&b.id))
            .transpose()?,
    };
    let tag_ids = match overrides.tag_ids {
        Some(ids) => ids,
        None => proposal
            .tags
            .iter()
            .map(|t| parse_stored(&t.id))
            .collect::<Result<_, _>>()?,
    };
    let description = overrides
        .description
        .filter(|d| !d.trim().is_empty())
        .unwrap_or_else(|| proposal.description.clone());
    let mut meta = Map::new();
    meta.insert("captured".into(), Value::String(CAPTURED_META.into()));
    Ok(SplitInput {
        id: None,
        date: parse_stored(&proposal.date)?,
        description,
        source_id,
        destination_id,
        amount: proposal.amount.clone(),
        currency: Some(proposal.currency.clone()),
        foreign_amount: None,
        foreign_currency: None,
        category_id,
        budget_id,
        bill_id: None,
        tag_ids,
        reconciled: false,
        notes: None,
        meta,
    })
}
