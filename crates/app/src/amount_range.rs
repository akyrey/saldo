//! The "amount from / up to" filter shared by the transaction list and the
//! reports: decimal strings in one currency, turned into minor units.

use saldo_core::Money;
use sqlx::SqliteConnection;

use crate::ctx::HouseholdCtx;
use crate::error::AppError;
use crate::{currencies, identity};

/// An amount range in minor units of one currency; all `None` means "any
/// amount". When a bound is set, only splits in `currency` match.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct AmountRange {
    pub(crate) currency: Option<String>,
    pub(crate) min: Option<i64>,
    pub(crate) max: Option<i64>,
}

/// Parses `min` and `max` (decimal strings, blank for "no bound") in
/// `currency`, or the household's primary currency when that is blank.
/// A range without bounds needs no lookup.
pub(crate) async fn parse(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    min: Option<&str>,
    max: Option<&str>,
    currency: Option<&str>,
) -> Result<AmountRange, AppError> {
    let (min, max) = (non_blank(min), non_blank(max));
    if min.is_none() && max.is_none() {
        return Ok(AmountRange::default());
    }
    let code = match non_blank(currency) {
        Some(code) => code.to_string(),
        None => identity::primary_currency(&mut *conn, ctx).await?,
    };
    let found = currencies::find(&mut *conn, &code, "currency").await?;
    let minor = |field: &str, text: Option<&str>| -> Result<Option<i64>, AppError> {
        let Some(text) = text else {
            return Ok(None);
        };
        let money = Money::parse_decimal(text, &found)
            .map_err(|e| AppError::invalid(field, e.to_string()))?;
        if money.minor() < 0 {
            return Err(AppError::invalid(field, "must not be negative"));
        }
        Ok(Some(money.minor()))
    };
    let low = minor("amount_min", min)?;
    let high = minor("amount_max", max)?;
    if let (Some(low), Some(high)) = (low, high)
        && low > high
    {
        return Err(AppError::invalid(
            "amount_min",
            "must not be greater than amount_max",
        ));
    }
    Ok(AmountRange {
        currency: Some(code),
        min: low,
        max: high,
    })
}

/// The trimmed text, or `None` when it is missing or blank.
// A plain `fn` rather than a closure: Rust infers that the returned `&str`
// borrows from the argument here, which it cannot do for a closure.
fn non_blank(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|t| !t.is_empty())
}
