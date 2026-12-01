//! Meal vouchers: paying an amount with vouchers of fixed face values, the
//! rest from another account.
//!
//! Amounts are minor units of one currency (the vouchers' face values and the
//! amount paid share it). The caller turns the result into splits.

use thiserror::Error;

/// The largest number of steps (the amount divided by the greatest common
/// divisor of the face values) the search will look at. With face values in
/// whole euros that is 10 000 000 €, far above any meal.
pub const MAX_STEPS: i64 = 1_000_000;

/// Caps on what the vouchers may cover. `None` means no cap.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VoucherLimits {
    /// The most vouchers one payment may use (a legal cap per payment, or
    /// the vouchers left on the account).
    pub max_count: Option<u32>,
    /// The most the vouchers may cover (the money left on a voucher account
    /// kept in the vouchers' currency).
    pub max_covered: Option<i64>,
}

/// How a payment is shared between vouchers and the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoucherSplit {
    /// Vouchers used.
    pub count: u32,
    /// The part paid with vouchers.
    pub covered: i64,
    /// The part left for the other account: `amount - covered`.
    pub remainder: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum VoucherError {
    #[error("at least one voucher value is needed")]
    NoFaceValues,
    #[error("voucher values must be more than zero")]
    FaceValueNotPositive,
    #[error("the amount must be more than zero")]
    AmountNotPositive,
    #[error("the amount is too large to split into vouchers")]
    TooLarge,
}

/// Checks a list of face values: at least one, each more than zero.
pub fn check_face_values(face_values: &[i64]) -> Result<(), VoucherError> {
    if face_values.is_empty() {
        return Err(VoucherError::NoFaceValues);
    }
    if face_values.iter().any(|value| *value <= 0) {
        return Err(VoucherError::FaceValueNotPositive);
    }
    Ok(())
}

/// Pays as much of `amount` as possible with vouchers, within `limits`.
/// When several combinations cover the same part, the one using the fewest
/// vouchers wins. Each face value can be used any number of times.
///
/// With face values 8.00 and 10.00: 14.00 is one 10.00 voucher and 4.00
/// left; 16.00 is two 8.00 vouchers and nothing left.
pub fn split_payment(
    amount: i64,
    face_values: &[i64],
    limits: VoucherLimits,
) -> Result<VoucherSplit, VoucherError> {
    check_face_values(face_values)?;
    if amount <= 0 {
        return Err(VoucherError::AmountNotPositive);
    }
    // Every sum of vouchers is a multiple of the greatest common divisor of
    // the face values, so the search works in steps of it.
    let step = face_values.iter().copied().fold(0, gcd);
    let ceiling = coverable_ceiling(amount, face_values, limits);
    let target = ceiling / step;
    if target > MAX_STEPS {
        return Err(VoucherError::TooLarge);
    }
    let fewest = fewest_vouchers(target, face_values, step);
    let max_count = limits.max_count.unwrap_or(u32::MAX);
    // `fewest[0]` is `Some(0)`, so the search always finds a sum.
    let (steps, count) = (0..fewest.len())
        .rev()
        .find_map(|s| fewest[s].filter(|n| *n <= max_count).map(|n| (s, n)))
        .unwrap_or((0, 0));
    let covered = i64::try_from(steps).map_or(0, |s| s * step);
    Ok(VoucherSplit {
        count,
        covered,
        remainder: amount - covered,
    })
}

/// The most the vouchers could cover: the amount, lowered by the caps.
fn coverable_ceiling(amount: i64, face_values: &[i64], limits: VoucherLimits) -> i64 {
    let mut ceiling = amount;
    if let Some(max_covered) = limits.max_covered {
        ceiling = ceiling.min(max_covered.max(0));
    }
    if let Some(max_count) = limits.max_count {
        let largest = face_values.iter().copied().max().unwrap_or(0);
        ceiling = ceiling.min(largest.saturating_mul(i64::from(max_count)));
    }
    ceiling
}

/// `fewest[s]` is the fewest vouchers adding up to exactly `s` steps, or
/// `None` when no combination does. Classic coin-change table.
fn fewest_vouchers(target: i64, face_values: &[i64], step: i64) -> Vec<Option<u32>> {
    let size = usize::try_from(target).unwrap_or(0) + 1;
    let sizes: Vec<usize> = face_values
        .iter()
        .filter_map(|value| usize::try_from(value / step).ok())
        .collect();
    let mut fewest: Vec<Option<u32>> = vec![None; size];
    fewest[0] = Some(0);
    for s in 1..size {
        fewest[s] = sizes
            .iter()
            .filter(|size| **size <= s)
            .filter_map(|size| fewest[s - size])
            .min()
            .map(|n| n + 1);
    }
    fewest
}

/// Greatest common divisor (Euclid).
fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const EIGHT: i64 = 800;
    const TEN: i64 = 1_000;

    fn split(amount: i64, values: &[i64], limits: VoucherLimits) -> VoucherSplit {
        split_payment(amount, values, limits).unwrap()
    }

    fn expect(count: u32, covered: i64, remainder: i64) -> VoucherSplit {
        VoucherSplit {
            count,
            covered,
            remainder,
        }
    }

    #[test]
    fn one_voucher_and_the_rest_for_fourteen_euros() {
        let result = split(1_400, &[TEN], VoucherLimits::default());
        assert_eq!(result, expect(1, 1_000, 400));
    }

    #[test]
    fn as_many_vouchers_as_fit() {
        let result = split(3_550, &[TEN], VoucherLimits::default());
        assert_eq!(result, expect(3, 3_000, 550));
    }

    #[test]
    fn mixed_values_cover_the_whole_amount_when_they_can() {
        // The README table of firefly-iii-webhooks.
        assert_eq!(
            split(1_400, &[EIGHT, TEN], VoucherLimits::default()),
            expect(1, 1_000, 400)
        );
        assert_eq!(
            split(1_600, &[EIGHT, TEN], VoucherLimits::default()),
            expect(2, 1_600, 0)
        );
        assert_eq!(
            split(6_633, &[EIGHT, TEN], VoucherLimits::default()),
            expect(7, 6_600, 33)
        );
    }

    #[test]
    fn the_fewest_vouchers_win_a_tie() {
        // 40.00 is 4 × 10.00 or 5 × 8.00.
        let result = split(4_000, &[EIGHT, TEN], VoucherLimits::default());
        assert_eq!(result, expect(4, 4_000, 0));
    }

    #[test]
    fn an_amount_below_every_voucher_uses_none() {
        let result = split(500, &[EIGHT, TEN], VoucherLimits::default());
        assert_eq!(result, expect(0, 0, 500));
    }

    #[test]
    fn the_count_cap_limits_the_vouchers() {
        let limits = VoucherLimits {
            max_count: Some(8),
            max_covered: None,
        };
        assert_eq!(split(10_000, &[TEN], limits), expect(8, 8_000, 2_000));
    }

    #[test]
    fn the_count_cap_can_change_the_combination() {
        // Uncapped, 18.00 is 8.00 + 10.00; with one voucher, 10.00 covers most.
        let limits = VoucherLimits {
            max_count: Some(1),
            max_covered: None,
        };
        assert_eq!(split(1_800, &[EIGHT, TEN], limits), expect(1, 1_000, 800));
    }

    #[test]
    fn a_zero_count_cap_uses_no_voucher() {
        let limits = VoucherLimits {
            max_count: Some(0),
            max_covered: None,
        };
        assert_eq!(split(1_400, &[TEN], limits), expect(0, 0, 1_400));
    }

    #[test]
    fn the_covered_cap_limits_the_part_paid_with_vouchers() {
        let limits = VoucherLimits {
            max_count: None,
            max_covered: Some(1_600),
        };
        assert_eq!(split(3_500, &[EIGHT, TEN], limits), expect(2, 1_600, 1_900));
    }

    #[test]
    fn a_negative_covered_cap_counts_as_zero() {
        let limits = VoucherLimits {
            max_count: None,
            max_covered: Some(-500),
        };
        assert_eq!(split(1_400, &[TEN], limits), expect(0, 0, 1_400));
    }

    #[test]
    fn face_values_are_checked() {
        let none = VoucherLimits::default();
        assert_eq!(
            split_payment(1_400, &[], none),
            Err(VoucherError::NoFaceValues)
        );
        assert_eq!(
            split_payment(1_400, &[TEN, 0], none),
            Err(VoucherError::FaceValueNotPositive)
        );
        assert_eq!(
            split_payment(0, &[TEN], none),
            Err(VoucherError::AmountNotPositive)
        );
    }

    #[test]
    fn a_huge_amount_with_tiny_steps_is_refused() {
        let result = split_payment(10_000_000_000, &[1], VoucherLimits::default());
        assert_eq!(result, Err(VoucherError::TooLarge));
    }

    #[test]
    fn a_count_cap_keeps_a_huge_amount_cheap() {
        let limits = VoucherLimits {
            max_count: Some(8),
            max_covered: None,
        };
        let result = split(10_000_000_000, &[1, TEN], limits);
        assert_eq!(result, expect(8, 8_000, 10_000_000_000 - 8_000));
    }

    /// Brute force over every voucher combination of up to `max` vouchers.
    fn best_by_brute_force(amount: i64, values: &[i64], max: u32) -> (i64, u32) {
        let mut best = (0, 0);
        let mut stack = vec![(0_i64, 0_u32, 0_usize)];
        while let Some((sum, count, from)) = stack.pop() {
            if sum > best.0 || (sum == best.0 && count < best.1) {
                best = (sum, count);
            }
            if count == max {
                continue;
            }
            for (index, value) in values.iter().enumerate().skip(from) {
                if sum + value <= amount {
                    stack.push((sum + value, count + 1, index));
                }
            }
        }
        best
    }

    proptest! {
        #[test]
        fn matches_a_brute_force_search(
            amount in 1_i64..6_000,
            values in proptest::collection::vec(100_i64..2_000, 1..4),
            max in 0_u32..6,
        ) {
            let limits = VoucherLimits { max_count: Some(max), max_covered: None };
            let result = split_payment(amount, &values, limits).unwrap();
            let (covered, count) = best_by_brute_force(amount, &values, max);
            prop_assert_eq!(result.covered, covered);
            prop_assert_eq!(result.count, count);
            prop_assert_eq!(result.covered + result.remainder, amount);
        }

        #[test]
        fn never_covers_more_than_allowed(
            amount in 1_i64..100_000,
            values in proptest::collection::vec(1_i64..5_000, 1..4),
            max_count in proptest::option::of(0_u32..20),
            max_covered in proptest::option::of(-1_000_i64..50_000),
        ) {
            let limits = VoucherLimits { max_count, max_covered };
            let result = split_payment(amount, &values, limits).unwrap();
            prop_assert!(result.covered >= 0 && result.covered <= amount);
            prop_assert!(result.remainder >= 0);
            prop_assert!(max_count.is_none_or(|max| result.count <= max));
            prop_assert!(max_covered.is_none_or(|max| result.covered <= max.max(0)));
            prop_assert_eq!(result.count == 0, result.covered == 0);
        }
    }
}
