//! Meal voucher plans (owner's request, 2026-12-01): a voucher account pays
//! as much of a new withdrawal as its vouchers cover, and the rest is booked
//! from another account in the same group. The split itself happens when a
//! transaction is created through the API ([`expand`]); this module stores
//! the plans.

mod expand;
mod repo;

use saldo_core::vouchers::check_face_values;
use saldo_core::{AccountId, Currency, Money};
use serde::Serialize;
use sqlx::{SqliteConnection, SqlitePool};

use crate::accounts::repo::{self as account_repo, AccountRow};
use crate::clock::{SharedClock, format_timestamp};
use crate::ctx::{HouseholdCtx, Origin};
use crate::currencies;
use crate::error::AppError;
use crate::events::{NewEvent, append_event};
pub(crate) use expand::expand;
use repo::PlanRow;

const PLAN_ENTITY: &str = "voucher_plan";
/// More voucher values than this is surely a typing mistake.
const MAX_FACE_VALUES: usize = 10;

/// A plan as the client sends it.
#[derive(Debug, Clone)]
pub struct PlanInput {
    /// Decimal strings in the rest account's currency, e.g. `["8.00", "10.00"]`.
    pub face_values: Vec<String>,
    /// The active asset account that pays what the vouchers do not cover.
    pub remainder_account_id: AccountId,
    /// The most vouchers one payment may use; `None` for no cap.
    pub max_per_payment: Option<i64>,
}

/// A voucher plan, as the API returns it and as plan events carry it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct VoucherPlanView {
    /// The voucher account.
    pub account_id: String,
    /// The account that pays the rest.
    pub remainder_account_id: String,
    /// The currency of the voucher values and of the rest.
    pub currency: String,
    /// Voucher values, smallest first, as decimal strings.
    pub face_values: Vec<String>,
    pub max_per_payment: Option<u32>,
    /// `true` when the voucher account is kept in another currency than the
    /// values (e.g. `TKT`): its amounts are numbers of vouchers and the
    /// value paid is the foreign amount. `false` when it holds money.
    pub counts_vouchers: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone)]
pub struct VoucherService {
    pool: SqlitePool,
    clock: SharedClock,
}

impl VoucherService {
    pub fn new(pool: SqlitePool, clock: SharedClock) -> Self {
        Self { pool, clock }
    }

    pub async fn get_plan(
        &self,
        ctx: &HouseholdCtx,
        account_id: AccountId,
    ) -> Result<VoucherPlanView, AppError> {
        let mut conn = self.pool.acquire().await?;
        let household_id = ctx.household_id.to_string();
        let row = repo::plan(&mut conn, &household_id, &account_id.to_string())
            .await?
            .ok_or(AppError::NotFound)?;
        plan_view(&mut conn, &household_id, row).await
    }

    /// Creates or replaces the plan of a voucher account. Returns the plan
    /// and whether it is new.
    pub async fn put_plan(
        &self,
        ctx: &HouseholdCtx,
        origin: Origin,
        account_id: AccountId,
        input: PlanInput,
    ) -> Result<(VoucherPlanView, bool), AppError> {
        let mut tx = crate::db::begin(&self.pool).await?;
        let household_id = ctx.household_id.to_string();
        let account = voucher_account(&mut tx, &household_id, &account_id.to_string()).await?;
        let remainder_id = input.remainder_account_id.to_string();
        let remainder = remainder_account(&mut tx, &household_id, &account, &remainder_id).await?;
        let currency = currencies::find(&mut tx, &remainder.currency_code, "currency").await?;
        let face_values = parse_face_values(&input.face_values, &currency)?;
        let max_per_payment = input.max_per_payment.map(check_max).transpose()?;
        let now = format_timestamp(self.clock.now());
        let existing = repo::plan(&mut tx, &household_id, &account.id).await?;
        let created = existing.is_none();
        let row = PlanRow {
            account_id: account.id.clone(),
            remainder_account_id: remainder.id,
            face_values: serde_json::to_string(&face_values)
                .map_err(|e| AppError::Internal(e.to_string()))?,
            max_per_payment: max_per_payment.map(i64::from),
            created_at: existing.map_or_else(|| now.clone(), |old| old.created_at),
            updated_at: now,
        };
        repo::upsert(&mut tx, &household_id, &row).await?;
        let view = plan_view(&mut tx, &household_id, row).await?;
        let verb = if created { "created" } else { "updated" };
        self.emit(&mut tx, ctx, origin, &view, verb).await?;
        tx.commit().await?;
        Ok((view, created))
    }

    /// Removes the plan; transactions already split stay as they are.
    pub async fn delete_plan(
        &self,
        ctx: &HouseholdCtx,
        origin: Origin,
        account_id: AccountId,
    ) -> Result<(), AppError> {
        let mut tx = crate::db::begin(&self.pool).await?;
        let household_id = ctx.household_id.to_string();
        let id = account_id.to_string();
        let row = repo::plan(&mut tx, &household_id, &id)
            .await?
            .ok_or(AppError::NotFound)?;
        let view = plan_view(&mut tx, &household_id, row).await?;
        repo::delete(&mut tx, &household_id, &id).await?;
        self.emit(&mut tx, ctx, origin, &view, "deleted").await?;
        tx.commit().await?;
        Ok(())
    }

    async fn emit(
        &self,
        conn: &mut SqliteConnection,
        ctx: &HouseholdCtx,
        origin: Origin,
        view: &VoucherPlanView,
        verb: &str,
    ) -> Result<(), AppError> {
        let id = view.account_id.clone();
        let event = NewEvent::new(&*self.clock, PLAN_ENTITY, verb, id, view)?;
        append_event(conn, ctx, origin, event).await?;
        Ok(())
    }
}

/// The account if it is one of the household's asset accounts (404 when not
/// the household's, 422 for another type).
async fn voucher_account(
    conn: &mut SqliteConnection,
    household_id: &str,
    account_id: &str,
) -> Result<AccountRow, AppError> {
    let account = account_repo::get(conn, household_id, account_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if account.account_type != "asset" {
        return Err(AppError::invalid(
            "account_id",
            "only asset accounts can hold meal vouchers",
        ));
    }
    Ok(account)
}

/// An active asset account of the household, not the voucher account.
async fn remainder_account(
    conn: &mut SqliteConnection,
    household_id: &str,
    voucher: &AccountRow,
    remainder_id: &str,
) -> Result<AccountRow, AppError> {
    let field = "remainder_account_id";
    let remainder = account_repo::get(conn, household_id, remainder_id)
        .await?
        .ok_or_else(|| AppError::invalid(field, "is not an account of this household"))?;
    if remainder.id == voucher.id {
        return Err(AppError::invalid(
            field,
            "must not be the voucher account itself",
        ));
    }
    if remainder.account_type != "asset" || !remainder.active {
        return Err(AppError::invalid(field, "must be an active asset account"));
    }
    Ok(remainder)
}

/// Parses the voucher values: at least one, each more than zero, sorted and
/// without repeats.
fn parse_face_values(texts: &[String], currency: &Currency) -> Result<Vec<i64>, AppError> {
    let field = "face_values";
    if texts.len() > MAX_FACE_VALUES {
        return Err(AppError::invalid(
            field,
            format!("at most {MAX_FACE_VALUES} values"),
        ));
    }
    let mut values = texts
        .iter()
        .map(|text| Money::parse_decimal(text.trim(), currency).map(|m| m.minor()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| AppError::invalid(field, e.to_string()))?;
    values.sort_unstable();
    values.dedup();
    check_face_values(&values).map_err(|e| AppError::invalid(field, e.to_string()))?;
    Ok(values)
}

fn check_max(max: i64) -> Result<u32, AppError> {
    u32::try_from(max)
        .ok()
        .filter(|m| *m > 0)
        .ok_or_else(|| AppError::invalid("max_per_payment", "must be more than zero"))
}

/// Reads the stored values back; a bad row is corrupt data, not user input.
fn stored_face_values(row: &PlanRow) -> Result<Vec<i64>, AppError> {
    let corrupt = || AppError::Internal(format!("bad face values on {}", row.account_id));
    let values: Vec<i64> = serde_json::from_str(&row.face_values).map_err(|_| corrupt())?;
    check_face_values(&values).map_err(|_| corrupt())?;
    Ok(values)
}

async fn plan_view(
    conn: &mut SqliteConnection,
    household_id: &str,
    row: PlanRow,
) -> Result<VoucherPlanView, AppError> {
    let missing = || AppError::Internal(format!("voucher plan {} lost an account", row.account_id));
    let account = account_repo::get(conn, household_id, &row.account_id)
        .await?
        .ok_or_else(missing)?;
    let remainder = account_repo::get(conn, household_id, &row.remainder_account_id)
        .await?
        .ok_or_else(missing)?;
    let currency = currencies::find(conn, &remainder.currency_code, "currency").await?;
    let face_values = stored_face_values(&row)?
        .into_iter()
        .map(|minor| Money::new(minor, currency.code()).to_decimal_string(&currency))
        .collect();
    Ok(VoucherPlanView {
        account_id: row.account_id,
        remainder_account_id: row.remainder_account_id,
        currency: remainder.currency_code.clone(),
        face_values,
        max_per_payment: row.max_per_payment.and_then(|m| u32::try_from(m).ok()),
        counts_vouchers: account.currency_code != remainder.currency_code,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

/// Why an account change would break a plan, if it would: an account that
/// pays the rest must stay active and cannot be deleted (`can_pay_rest`
/// false). Deleting a voucher account removes its plan.
pub(crate) async fn account_change_conflict(
    conn: &mut SqliteConnection,
    household_id: &str,
    account_id: &str,
    can_pay_rest: bool,
) -> Result<Option<&'static str>, AppError> {
    if !can_pay_rest && repo::pays_rest(conn, household_id, account_id).await? {
        return Ok(Some(
            "the account pays the rest of a meal voucher plan; choose another account first",
        ));
    }
    Ok(None)
}

/// Every plan of the household, for the export.
pub(crate) async fn all_in(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
) -> Result<Vec<VoucherPlanView>, AppError> {
    let household_id = ctx.household_id.to_string();
    let mut plans = Vec::new();
    for row in repo::plans(conn, &household_id).await? {
        plans.push(plan_view(conn, &household_id, row).await?);
    }
    Ok(plans)
}
