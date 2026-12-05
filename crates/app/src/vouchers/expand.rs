//! Splitting a new withdrawal from a voucher account: the vouchers pay what
//! they can cover, the plan's rest account pays the rest, in the same group.

use std::collections::HashMap;

use saldo_core::vouchers::VoucherError;
use saldo_core::vouchers::{VoucherLimits, VoucherSplit, split_payment};
use saldo_core::{AccountId, Currency, Money};
use sqlx::SqliteConnection;

use super::repo::{self, PlanRow};
use super::stored_face_values;
use crate::accounts::repo::{self as account_repo, AccountRow};
use crate::ctx::HouseholdCtx;
use crate::currencies;
use crate::error::{AppError, parse_stored};
use crate::transactions::{SplitInput, TransactionInput};

/// A plan with what the split needs loaded.
struct Plan {
    voucher: AccountRow,
    remainder: AccountRow,
    remainder_id: AccountId,
    /// The voucher account's currency.
    voucher_currency: Currency,
    /// The currency of the values and of the rest.
    currency: Currency,
    face_values: Vec<i64>,
    max_per_payment: Option<u32>,
    /// Minor units of the voucher account still free: its balance minus what
    /// earlier splits of this group took.
    available: i64,
}

impl Plan {
    /// The voucher account counts vouchers (e.g. `TKT`) rather than money.
    fn counts_vouchers(&self) -> bool {
        self.voucher_currency.code() != self.currency.code()
    }

    /// One voucher in the voucher account's minor units, when it counts them.
    fn unit(&self) -> i64 {
        10_i64.pow(u32::from(self.voucher_currency.decimal_places()))
    }

    fn limits(&self) -> VoucherLimits {
        let available = self.available.max(0);
        if self.counts_vouchers() {
            let left = u32::try_from(available / self.unit()).unwrap_or(u32::MAX);
            let max_count = self.max_per_payment.map_or(left, |max| max.min(left));
            VoucherLimits {
                max_count: Some(max_count),
                max_covered: None,
            }
        } else {
            VoucherLimits {
                max_count: self.max_per_payment,
                max_covered: Some(available),
            }
        }
    }
}

/// Rewrites every split that spends from a voucher account with a plan:
/// the vouchers cover as much as they can (within the plan's cap and what is
/// left on the account), and a split from the rest account pays the rest.
/// When no voucher fits, the whole split moves to the rest account. Splits
/// that do not qualify are left unchanged; validation runs afterwards.
pub(crate) async fn expand(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    input: TransactionInput,
) -> Result<TransactionInput, AppError> {
    let household_id = ctx.household_id.to_string();
    let allow_inactive_accounts = input.allow_inactive_accounts;
    let mut plans: HashMap<String, Option<Plan>> = HashMap::new();
    let mut splits = Vec::with_capacity(input.splits.len());
    let mut expanded = false;
    for (index, split) in input.splits.into_iter().enumerate() {
        let source = split.source_id.to_string();
        if !plans.contains_key(&source) {
            let loaded = load_plan(conn, &household_id, &source).await?;
            plans.insert(source.clone(), loaded);
        }
        let Some(plan) = plans.get_mut(&source).and_then(Option::as_mut) else {
            splits.push(split);
            continue;
        };
        let Some(payment) = payment(conn, &household_id, plan, &split).await? else {
            splits.push(split);
            continue;
        };
        let result = split_payment(payment, &plan.face_values, plan.limits())
            .map_err(|e| too_large(index, plan, e))?;
        let (parts, used) = book(plan, split, result);
        plan.available -= used;
        expanded |= parts.len() > 1;
        splits.extend(parts);
    }
    // A group of several splits reads better with a title.
    let title = match input.title {
        None if expanded => splits.first().map(|s| s.description.clone()),
        title => title,
    };
    Ok(TransactionInput {
        title,
        splits,
        allow_inactive_accounts,
    })
}

fn too_large(index: usize, plan: &Plan, error: VoucherError) -> AppError {
    let field = if plan.counts_vouchers() {
        "foreign_amount"
    } else {
        "amount"
    };
    AppError::invalid(format!("splits[{index}].{field}"), error.to_string())
}

async fn load_plan(
    conn: &mut SqliteConnection,
    household_id: &str,
    account_id: &str,
) -> Result<Option<Plan>, AppError> {
    let Some(row) = repo::plan(conn, household_id, account_id).await? else {
        return Ok(None);
    };
    let PlanRow {
        remainder_account_id,
        max_per_payment,
        ..
    } = &row;
    let missing = || AppError::Internal(format!("voucher plan {account_id} lost an account"));
    let voucher = account_repo::get(conn, household_id, account_id)
        .await?
        .ok_or_else(missing)?;
    let remainder = account_repo::get(conn, household_id, remainder_account_id)
        .await?
        .ok_or_else(missing)?;
    let voucher_currency = currencies::find(conn, &voucher.currency_code, "currency").await?;
    let currency = currencies::find(conn, &remainder.currency_code, "currency").await?;
    let available = account_repo::balance_minor(conn, household_id, &voucher, None).await?;
    Ok(Some(Plan {
        remainder_id: parse_stored(&remainder.id)?,
        face_values: stored_face_values(&row)?,
        max_per_payment: max_per_payment.and_then(|m| u32::try_from(m).ok()),
        voucher,
        remainder,
        voucher_currency,
        currency,
        available,
    }))
}

/// What the split pays, in the plan's currency, if the plan applies to it:
/// a withdrawal (to an expense account) whose value is the foreign amount
/// when the account counts vouchers, or the amount itself when it holds
/// money. Anything unreadable is left to validation.
async fn payment(
    conn: &mut SqliteConnection,
    household_id: &str,
    plan: &Plan,
    split: &SplitInput,
) -> Result<Option<i64>, AppError> {
    let destination = split.destination_id.to_string();
    let Some(destination) = account_repo::get(conn, household_id, &destination).await? else {
        return Ok(None);
    };
    if destination.account_type != "expense" {
        return Ok(None);
    }
    let own_currency = split
        .currency
        .as_deref()
        .is_none_or(|code| code == plan.voucher.currency_code);
    if !own_currency {
        return Ok(None);
    }
    let text = if plan.counts_vouchers() {
        let foreign = split.foreign_currency.as_deref() == Some(&plan.remainder.currency_code);
        split.foreign_amount.as_deref().filter(|_| foreign)
    } else {
        split
            .foreign_amount
            .is_none()
            .then_some(split.amount.as_str())
    };
    let parsed = text.and_then(|t| Money::parse_decimal(t, &plan.currency).ok());
    Ok(parsed.map(|m| m.minor()).filter(|minor| *minor > 0))
}

/// The splits that replace `split`, and how much of the voucher account
/// they use (in its minor units).
fn book(plan: &Plan, split: SplitInput, result: VoucherSplit) -> (Vec<SplitInput>, i64) {
    let money =
        |minor: i64| Money::new(minor, plan.currency.code()).to_decimal_string(&plan.currency);
    let rest = |amount: i64| SplitInput {
        source_id: plan.remainder_id,
        amount: money(amount),
        currency: None,
        foreign_amount: None,
        foreign_currency: None,
        ..split.clone()
    };
    if result.count == 0 {
        return (vec![rest(result.remainder)], 0);
    }
    let (vouchers, used) = if plan.counts_vouchers() {
        let used = i64::from(result.count) * plan.unit();
        let amount = Money::new(used, plan.voucher_currency.code())
            .to_decimal_string(&plan.voucher_currency);
        let vouchers = SplitInput {
            amount,
            foreign_amount: Some(money(result.covered)),
            foreign_currency: Some(plan.remainder.currency_code.clone()),
            ..split.clone()
        };
        (vouchers, used)
    } else {
        let vouchers = SplitInput {
            amount: money(result.covered),
            ..split.clone()
        };
        (vouchers, result.covered)
    };
    let mut parts = vec![vouchers];
    if result.remainder > 0 {
        parts.push(rest(result.remainder));
    }
    (parts, used)
}
