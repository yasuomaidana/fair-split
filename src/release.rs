//! Cumulative proportional release of a total across partial increments.

use crate::{Error, Result, round_half_even};

fn validate_release_inputs(base: i64, increments: &[i64]) -> Result<()> {
    if base <= 0 {
        return Err(Error::InvalidBase { base });
    }
    if let Some(&increment) = increments.iter().find(|&&inc| inc < 0) {
        return Err(Error::InvalidIncrement { increment });
    }
    let sum = increments
        .iter()
        .try_fold(0_i128, |acc, &inc| acc.checked_add(i128::from(inc)))
        .ok_or(Error::Overflow)?;
    if sum > i128::from(base) {
        return Err(Error::IncrementsExceedBase { sum, base });
    }
    Ok(())
}

/// Releases `total` across non-negative `increments` measured against `base`.
///
/// After each increment, the cumulative released amount equals
/// `round_half_even(total * prefix_sum, base)` in `i128` precision, and each returned
/// entry is the delta from the previous cumulative release. Consequently, cumulative
/// release is monotone, never exceeds `|total|`, and equals `total` when
/// `∑ increments == base`.
///
/// # Examples
///
/// ```
/// use fair_split::proportional_release;
///
/// assert_eq!(proportional_release(1600, 11600, &[5800, 5800])?, vec![800, 800]);
/// assert_eq!(proportional_release(1600, 11600, &[1, 11599])?, vec![0, 1600]);
/// assert_eq!(proportional_release(10, 4, &[1, 1])?, vec![2, 3]);
/// # Ok::<(), fair_split::Error>(())
/// ```
///
/// # Errors
///
/// Checks run in this order, and the first failure is returned:
///
/// - [`Error::InvalidBase`] if `base <= 0`.
/// - [`Error::InvalidIncrement`] if any increment is negative.
/// - [`Error::IncrementsExceedBase`] if the increments sum exceeds `base`.
/// - [`Error::Overflow`] if a released delta does not fit in `i64`.
pub fn proportional_release(total: i64, base: i64, increments: &[i64]) -> Result<Vec<i64>> {
    validate_release_inputs(base, increments)?;

    let mut released = Vec::with_capacity(increments.len());
    let mut cum_inc: i128 = 0;
    let mut prev_released: i128 = 0;
    let base_i128 = i128::from(base);
    let total_i128 = i128::from(total);

    for &inc in increments {
        cum_inc += i128::from(inc);
        let cum_released = i128::from(round_half_even(total_i128 * cum_inc, base_i128)?);
        let delta = i64::try_from(cum_released - prev_released).map_err(|_| Error::Overflow)?;
        released.push(delta);
        prev_released = cum_released;
    }

    Ok(released)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case(1600, 11600, &[5800, 5800], vec![800, 800])]
    #[case(1600, 11600, &[1, 11599], vec![0, 1600])]
    #[case(10, 3, &[1, 1, 1], vec![3, 4, 3])]
    #[case(10, 4, &[1, 1], vec![2, 3])]
    #[case(100, 10, &[0, 3, 0, 7], vec![0, 30, 0, 70])]
    #[case(100, 10, &[], vec![])]
    #[case(0, 10, &[3, 7], vec![0, 0])]
    #[case(-1600, 11600, &[5800, 5800], vec![-800, -800])]
    #[case(-1600, 11600, &[1, 11599], vec![0, -1600])]
    #[case(-10, 3, &[1, 1, 1], vec![-3, -4, -3])]
    #[case(i64::MAX, i64::MAX, &[1, i64::MAX - 1], vec![1, i64::MAX - 1])]
    #[case(i64::MIN, i64::MAX, &[0, i64::MAX], vec![0, i64::MIN])]
    #[case(i64::MIN, 2, &[1, 1], vec![i64::MIN / 2, i64::MIN / 2])]
    fn releases_proportionally(
        #[case] total: i64,
        #[case] base: i64,
        #[case] increments: &[i64],
        #[case] expected: Vec<i64>,
    ) {
        assert_eq!(proportional_release(total, base, increments), Ok(expected));
    }

    #[rstest]
    #[case(0, &[1], Error::InvalidBase { base: 0 })]
    #[case(-5, &[], Error::InvalidBase { base: -5 })]
    #[case(10, &[2, -1], Error::InvalidIncrement { increment: -1 })]
    #[case(10, &[6, 5], Error::IncrementsExceedBase { sum: 11, base: 10 })]
    #[case(
        i64::MAX,
        &[i64::MAX, 1],
        Error::IncrementsExceedBase {
            sum: i128::from(i64::MAX) + 1,
            base: i64::MAX,
        }
    )]
    fn rejects_invalid_release_inputs(
        #[case] base: i64,
        #[case] increments: &[i64],
        #[case] expected: Error,
    ) {
        assert_eq!(proportional_release(100, base, increments), Err(expected));
    }
}
