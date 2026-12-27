//! Smallest constant amount that clears a growing balance in a given number of steps.

use crate::{Error, Result, Scale, mul_ratio, round_half_even};

/// Returns the smallest whole amount that brings a growing `balance` to zero or below in `steps`
/// steps.
///
/// Each step replaces `balance` by
/// `balance + round_half_even(balance * ratio, ratio_scale) - amount`. The result is exact for that
/// rounding: the returned amount clears the balance within `steps` steps, every larger amount does
/// too, and one unit less does not. The last step may leave the balance below zero.
///
/// A balance that is already zero or below needs `0`. With `ratio == 0` the result is
/// `balance / steps` rounded up.
///
/// The search tries at most 63 amounts and simulates up to `steps` steps for each.
///
/// # Examples
///
/// ```
/// use fair_split::{Scale, smallest_clearing_amount};
///
/// // 1000 grows by 1 % per step: 1000 -> 670 -> 337 -> 0.
/// assert_eq!(smallest_clearing_amount(1_000, 1, Scale::CENTI, 3)?, 340);
/// // Without growth: 10 / 3, rounded up.
/// assert_eq!(smallest_clearing_amount(10, 0, Scale::UNITY, 3)?, 4);
/// # Ok::<(), fair_split::Error>(())
/// ```
///
/// # Errors
///
/// - [`Error::InvalidIncrement`] if `ratio` is negative.
/// - [`Error::DivisionByZero`] if `steps == 0` and `balance` is positive.
/// - [`Error::Overflow`] if the result exceeds `i64`.
pub fn smallest_clearing_amount(
    balance: i64,
    ratio: i64,
    ratio_scale: Scale,
    steps: u32,
) -> Result<i64> {
    if ratio < 0 {
        return Err(Error::InvalidIncrement { increment: ratio });
    }
    if balance <= 0 {
        return Ok(0);
    }
    if steps == 0 {
        return Err(Error::DivisionByZero);
    }

    // An amount equal to the first growth never lowers the balance, so the result is above it: if
    // the growth exceeds `i64`, so does the result. The whole grown balance clears in one step.
    let mut too_small = i128::from(mul_ratio(balance, ratio, ratio_scale)?);
    let mut enough = i128::from(balance) + too_small;
    while enough - too_small > 1 {
        let middle = too_small + (enough - too_small) / 2;
        if clears(balance, ratio, ratio_scale, steps, middle)? {
            enough = middle;
        } else {
            too_small = middle;
        }
    }
    i64::try_from(enough).map_err(|_| Error::Overflow)
}

/// Whether `amount` brings a positive `balance` to zero or below within `steps` steps.
fn clears(balance: i64, ratio: i64, scale: Scale, steps: u32, amount: i128) -> Result<bool> {
    let mut current = i128::from(balance);
    for _ in 0..steps {
        // `current` never exceeds the starting `i64` balance, so the product fits in `i128`.
        let growth = round_half_even(current * i128::from(ratio), i128::from(scale.get()))?;
        let next = current + i128::from(growth) - amount;
        if next <= 0 {
            return Ok(true);
        }
        // Growth does not decrease with the balance: one step that fails to lower it means none will.
        if next >= current {
            return Ok(false);
        }
        current = next;
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::already_clear(0, 1, 100, 3, 0)]
    #[case::already_below_zero(-5, 1, 100, 3, 0)]
    #[case::already_clear_without_steps(0, 1, 100, 0, 0)]
    #[case::no_growth_exact(9, 0, 100, 3, 3)]
    #[case::no_growth_rounds_up(10, 0, 100, 3, 4)]
    #[case::one_step(1_000, 1, 100, 1, 1_010)]
    #[case::rounding_lowers_the_answer(1_000, 1, 100, 3, 340)]
    #[case::ratio_above_one(100, 3, 1, 2, 320)]
    #[case::must_exceed_the_growth(3, 1, 2, 100, 3)]
    #[case::largest_answer(i64::MAX, 0, 1, 1, i64::MAX)]
    #[case::wide_intermediates(i64::MAX, 1, 2, 100, 4_611_686_018_427_387_916)]
    fn finds_the_smallest_amount(
        #[case] balance: i64,
        #[case] ratio: i64,
        #[case] scale: i64,
        #[case] steps: u32,
        #[case] expected: i64,
    ) {
        let found = Scale::new(scale)
            .and_then(|scale| smallest_clearing_amount(balance, ratio, scale, steps));
        assert_eq!(found, Ok(expected));
    }

    #[rstest]
    #[case::no_steps(1, 0, 0, Error::DivisionByZero)]
    #[case::negative_ratio(1, -1, 3, Error::InvalidIncrement { increment: -1 })]
    #[case::negative_ratio_on_a_clear_balance(0, -1, 3, Error::InvalidIncrement { increment: -1 })]
    #[case::answer_exceeds_i64(i64::MAX, 1, 1, Error::Overflow)]
    #[case::growth_exceeds_i64(i64::MAX, 2, 3, Error::Overflow)]
    fn rejects_unanswerable_inputs(
        #[case] balance: i64,
        #[case] ratio: i64,
        #[case] steps: u32,
        #[case] expected: Error,
    ) {
        assert_eq!(
            smallest_clearing_amount(balance, ratio, Scale::UNITY, steps),
            Err(expected)
        );
    }
}
