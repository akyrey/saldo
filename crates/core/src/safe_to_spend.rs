//! "Safe to spend this month" (Phase 10): this month's income, received and
//! planned, minus everything spent or committed this month. The app gathers
//! the parts; this module only adds them up and does the date arithmetic.

use chrono::NaiveDate;

use crate::goal::months_until;

/// Every part in minor units of one currency, all non-negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Parts {
    pub income_received: i64,
    pub income_planned: i64,
    pub spent: i64,
    pub bills: i64,
    pub planned: i64,
    pub budgets: i64,
    pub piggy_banks: i64,
    pub savings_transfers: i64,
    /// Payments past months suggest are still to come (no bill or
    /// recurrence covers them).
    pub likely: i64,
    /// What categories usually cost per month and is still to come.
    pub usual: i64,
}

/// Income minus everything spent or set aside; `None` on overflow.
pub fn safe_to_spend(p: &Parts) -> Option<i64> {
    let income = p.income_received.checked_add(p.income_planned)?;
    [
        p.spent,
        p.bills,
        p.planned,
        p.budgets,
        p.piggy_banks,
        p.savings_transfers,
        p.likely,
        p.usual,
    ]
    .into_iter()
    .try_fold(income, i64::checked_sub)
}

/// Per day left (today counts), rounded towards minus infinity so a
/// shortfall is never understated. `days_left` is at least 1.
pub fn per_day(amount: i64, days_left: i64) -> i64 {
    amount.div_euclid(days_left.max(1))
}

/// How many of the latest complete months the short median looks at.
pub const RECENT_MONTHS: usize = 3;

/// What a category usually costs per month, leaning high: the larger of the
/// median over all `months` (complete months, oldest first, zero when
/// nothing was spent) and the median over the last [`RECENT_MONTHS`]. A
/// median is what a typical month costs, so one big payment in a rarely used
/// category does not count as usual, while a recent rise still shows.
pub fn usual_monthly(months: &[i64]) -> i64 {
    let recent = &months[months.len().saturating_sub(RECENT_MONTHS)..];
    median(months).max(median(recent))
}

/// What is still to come of a `usual` month with `spent` already spent and
/// `days_left` of `days_in_month` left (today included), leaning high: the
/// larger of what is left of the usual amount and the usual daily pace for
/// the days left (rounded up). Never negative.
pub fn still_to_come(usual: i64, spent: i64, days_left: i64, days_in_month: i64) -> i64 {
    let days_in_month = days_in_month.max(1);
    let days_left = days_left.clamp(0, days_in_month);
    let by_amount = usual.saturating_sub(spent);
    let pace = i128::from(usual.max(0)) * i128::from(days_left);
    let by_pace = ceil_div(pace, i128::from(days_in_month));
    by_amount.max(by_pace).max(0)
}

/// The middle value; with an even count the mean of the middle two, rounded
/// up. Zero when there are no values.
fn median(values: &[i64]) -> i64 {
    // `to_vec` copies the slice, like `$sorted = $values; sort($sorted);` in
    // PHP: the caller's months stay in date order.
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let middle = sorted.len() / 2;
    match sorted.len() {
        0 => 0,
        n if n % 2 == 1 => sorted[middle],
        _ => ceil_div(
            i128::from(sorted[middle - 1]) + i128::from(sorted[middle]),
            2,
        ),
    }
}

/// `n / d` rounded towards plus infinity, for `d > 0`; saturates at i64.
fn ceil_div(n: i128, d: i128) -> i64 {
    let quotient = n.div_euclid(d) + i128::from(n.rem_euclid(d) != 0);
    i64::try_from(quotient).unwrap_or(if quotient < 0 { i64::MIN } else { i64::MAX })
}

/// What a piggy bank with a target date needs this month: the rest of the
/// target spread over the months left (this one included, rounded up),
/// minus what was already added this month. Never negative.
pub fn piggy_bank_need(
    target: i64,
    saved: i64,
    added_this_month: i64,
    today: NaiveDate,
    target_date: NaiveDate,
) -> i64 {
    let months = months_until(today, target_date);
    // Everything saved before this month is already behind us.
    let rest = target.saturating_sub(saved.saturating_sub(added_this_month));
    if months <= 0 || rest <= 0 {
        return 0;
    }
    let monthly = rest / months + i64::from(rest % months != 0);
    monthly.saturating_sub(added_this_month).max(0)
}

/// The share of `available` that belongs to `[from, month_end]`, when the
/// limit's rest runs `[from, limit_end]`: prorated by days, rounded down.
pub fn prorate(available: i64, from: NaiveDate, month_end: NaiveDate, limit_end: NaiveDate) -> i64 {
    if available <= 0 || limit_end < from {
        return 0;
    }
    let in_month = (month_end.min(limit_end) - from).num_days() + 1;
    let in_limit = (limit_end - from).num_days() + 1;
    let share = i128::from(available) * i128::from(in_month) / i128::from(in_limit);
    i64::try_from(share).unwrap_or(available)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, day).unwrap()
    }

    #[test]
    fn adds_income_and_subtracts_the_rest() {
        let parts = Parts {
            income_received: 200_000,
            income_planned: 10_000,
            spent: 50_000,
            bills: 80_000,
            planned: 5_000,
            budgets: 20_000,
            piggy_banks: 10_000,
            savings_transfers: 15_000,
            likely: 4_000,
            usual: 6_000,
        };
        assert_eq!(safe_to_spend(&parts), Some(20_000));
        let short = Parts {
            spent: 300_000,
            ..parts
        };
        assert_eq!(safe_to_spend(&short), Some(-230_000));
        let huge = Parts {
            spent: i64::MIN,
            ..Parts::default()
        };
        assert_eq!(safe_to_spend(&huge), None);
    }

    #[test]
    fn per_day_rounds_down_even_below_zero() {
        assert_eq!(per_day(1000, 3), 333);
        assert_eq!(per_day(-1000, 3), -334);
        assert_eq!(per_day(500, 0), 500);
    }

    #[test]
    fn piggy_banks_spread_the_rest_over_the_months_left() {
        // 1200 still to save by end of February: Nov, Dec, Jan, Feb = 4 months.
        let feb = NaiveDate::from_ymd_opt(2027, 2, 28).unwrap();
        assert_eq!(piggy_bank_need(1500, 300, 0, d(11, 20), feb), 300);
        // 100 already added this month counts towards it.
        assert_eq!(piggy_bank_need(1500, 400, 100, d(11, 20), feb), 200);
        // Rounded up: 1000 over 3 months.
        let jan = NaiveDate::from_ymd_opt(2027, 1, 31).unwrap();
        assert_eq!(piggy_bank_need(1000, 0, 0, d(11, 20), jan), 334);
        assert_eq!(piggy_bank_need(1000, 1000, 0, d(11, 20), jan), 0);
        assert_eq!(piggy_bank_need(1000, 0, 0, d(11, 20), d(10, 1)), 0);
    }

    #[test]
    fn prorates_limits_running_past_the_month() {
        // A limit with 300 left until 31 December, from 21 November: 10 of 41 days.
        assert_eq!(prorate(300, d(11, 21), d(11, 30), d(12, 31)), 73);
        // Ends within the month: all of it.
        assert_eq!(prorate(300, d(11, 21), d(11, 30), d(11, 30)), 300);
        assert_eq!(prorate(-5, d(11, 21), d(11, 30), d(11, 30)), 0);
    }

    #[test]
    fn usual_spending_takes_the_higher_median() {
        // Six months of 380, the last three of 420: 420 is usual.
        let mut months = [38_000; 6];
        months[3..].fill(42_000);
        assert_eq!(usual_monthly(&months), 42_000);
        // A steady half year with a quiet last quarter: the half year wins.
        assert_eq!(usual_monthly(&[400, 400, 400, 100, 100, 100]), 250);
        // One big payment in an otherwise empty half year is not usual.
        assert_eq!(usual_monthly(&[112_300, 0, 0, 0, 3_340, 0]), 0);
        // One spike among regular months does not lift the month.
        assert_eq!(
            usual_monthly(&[9_000, 30_445, 12_000, 4_300, 2_000, 74_999]),
            10_500
        );
        // Even counts take the mean of the middle two, rounded up.
        assert_eq!(usual_monthly(&[1, 2]), 2);
        assert_eq!(usual_monthly(&[]), 0);
        assert_eq!(usual_monthly(&[0; 6]), 0);
        assert_eq!(usual_monthly(&[-3, 0]), -1, "rounded towards plus infinity");
    }

    #[test]
    fn still_to_come_keeps_the_higher_of_amount_left_and_pace() {
        // 420 usual, 90 spent, 27 of 31 days left: 330 by amount, 365.81 by pace.
        assert_eq!(still_to_come(42_000, 9_000, 27, 31), 36_581);
        // Behind pace: the amount left wins.
        assert_eq!(still_to_come(42_000, 0, 27, 31), 42_000);
        // Already spent more than usual: the pace still counts.
        assert_eq!(still_to_come(42_000, 50_000, 10, 30), 14_000);
        // The last day, nothing usual, or nonsense days.
        assert_eq!(still_to_come(42_000, 42_000, 1, 31), 1_355);
        assert_eq!(still_to_come(0, 0, 27, 31), 0);
        assert_eq!(still_to_come(42_000, 0, 5, 0), 42_000);
    }
}
