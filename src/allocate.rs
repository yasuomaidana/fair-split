//! Deterministic proportional allocation: largest remainder ([`allocate`]) and
//! half-even rounding with a single residue share ([`allocate_half_even`]).

use core::cmp::Ordering;

use crate::{Error, Result, round_half_even};

/// Tie-breaking policy for assigning rounding remainder units across shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum ResiduePolicy<'a> {
    /// Break remainder ties by largest weight, then lowest index.
    #[default]
    LargestWeight,
    /// Break remainder ties in cyclic index order starting at `index`.
    Index(usize),
    /// Break remainder ties by ascending caller-supplied rank, then lowest index.
    Ranked(&'a [u32]),
}

/// Splits `total` proportionally across non-negative `weights` so that `∑ parts == total`.
///
/// Uses largest-remainder (Hamilton) allocation in `i128` precision: each part receives
/// `trunc(total * weight / ∑weights)`, and the remaining `|total - ∑parts|` units are
/// distributed one unit at a time to the shares with the largest remainders. Ties are
/// resolved according to `policy`.
///
/// # Examples
///
/// ```
/// use fair_split::{ResiduePolicy, allocate};
///
/// assert_eq!(
///     allocate(100, &[1, 1, 1], ResiduePolicy::Ranked(&[30, 10, 20]))?,
///     vec![33, 34, 33]
/// );
/// # Ok::<(), fair_split::Error>(())
/// ```
///
/// # Errors
///
/// - [`Error::EmptyInput`] if `weights` is empty.
/// - [`Error::InvalidWeight`] if any weight is negative.
/// - [`Error::IndexOutOfBounds`] if `policy` is [`ResiduePolicy::Index`] with `index >= weights.len()`.
/// - [`Error::LengthMismatch`] if `policy` is [`ResiduePolicy::Ranked`] and `ranks.len() != weights.len()`.
/// - [`Error::DivisionByZero`] if all weights are zero.
/// - [`Error::Overflow`] if an intermediate or final value exceeds `i64`.
pub fn allocate(total: i64, weights: &[i64], policy: ResiduePolicy<'_>) -> Result<Vec<i64>> {
    let (index, ranks_len) = match policy {
        ResiduePolicy::LargestWeight => (None, None),
        ResiduePolicy::Index(index) => (Some(index), None),
        ResiduePolicy::Ranked(ranks) => (None, Some(ranks.len())),
    };
    let weight_sum = validate_inputs(weights, index, ranks_len)?;
    let (mut parts, remainders, allocated) = initial_quotients(total, weights, weight_sum)?;
    distribute_remainder(
        &mut parts,
        &remainders,
        weights,
        policy,
        (total as i128) - allocated,
    )?;
    Ok(parts)
}

fn distribute_remainder(
    parts: &mut [i64],
    remainders: &[u128],
    weights: &[i64],
    policy: ResiduePolicy<'_>,
    delta: i128,
) -> Result<()> {
    let remaining = usize::try_from(delta.unsigned_abs()).map_err(|_| Error::Overflow)?;
    if remaining == 0 {
        return Ok(());
    }
    let step: i64 = if delta >= 0 { 1 } else { -1 };
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by(|&a, &b| {
        remainders[b]
            .cmp(&remainders[a])
            .then_with(|| tie_cmp(a, b, weights, policy))
    });
    for &idx in order.iter().take(remaining) {
        parts[idx] = parts[idx].checked_add(step).ok_or(Error::Overflow)?;
    }
    Ok(())
}

/// The share that absorbs the whole rounding residue in [`allocate_half_even`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ResidueTarget {
    /// The share with the largest weight; the lowest index among equal weights.
    #[default]
    LargestWeight,
    /// The share at this index, whatever its weight.
    Index(usize),
}

/// Splits `total` proportionally across non-negative `weights`, rounding each part
/// half-even and giving the whole rounding residue to one share, so that `∑ parts == total`.
///
/// Each part is first `round_half_even(total * weight / ∑weights)` in `i128` precision.
/// The residue `total - ∑parts` (at most half a unit per share in magnitude) is then added
/// to the single share chosen by `target`. Every other share keeps its half-even rounded
/// value; the target may move by more than one unit, and a zero-weight target can receive
/// a non-zero residue.
///
/// This is a different rule from [`allocate`], which hands out the residue one unit at a
/// time by largest remainder, so the two can disagree for the same inputs.
///
/// # Examples
///
/// ```
/// use fair_split::{ResiduePolicy, ResidueTarget, allocate, allocate_half_even};
///
/// // 5 / 3 rounds to 2 for every share; the residue of -1 goes to index 0.
/// assert_eq!(allocate_half_even(5, &[1, 1, 1], ResidueTarget::Index(0))?, vec![1, 2, 2]);
/// // Largest remainder gives the two spare units to indices 0 and 1 instead.
/// assert_eq!(allocate(5, &[1, 1, 1], ResiduePolicy::Index(0))?, vec![2, 2, 1]);
///
/// assert_eq!(allocate_half_even(100, &[1, 1, 1], ResidueTarget::LargestWeight)?, vec![34, 33, 33]);
/// # Ok::<(), fair_split::Error>(())
/// ```
///
/// # Errors
///
/// - [`Error::EmptyInput`] if `weights` is empty.
/// - [`Error::InvalidWeight`] if any weight is negative.
/// - [`Error::IndexOutOfBounds`] if `target` is [`ResidueTarget::Index`] with `index >= weights.len()`.
/// - [`Error::DivisionByZero`] if all weights are zero.
/// - [`Error::Overflow`] if an intermediate or final value exceeds `i64`.
pub fn allocate_half_even(total: i64, weights: &[i64], target: ResidueTarget) -> Result<Vec<i64>> {
    let index = match target {
        ResidueTarget::LargestWeight => None,
        ResidueTarget::Index(index) => Some(index),
    };
    let weight_sum = validate_inputs(weights, index, None)?;

    let mut parts = Vec::with_capacity(weights.len());
    let mut allocated: i128 = 0;
    for &weight in weights {
        let part = round_half_even((total as i128) * (weight as i128), weight_sum)?;
        allocated += part as i128;
        parts.push(part);
    }

    let target_index = index.unwrap_or_else(|| largest_weight_index(weights));
    let residue = i64::try_from((total as i128) - allocated).map_err(|_| Error::Overflow)?;
    parts[target_index] = parts[target_index]
        .checked_add(residue)
        .ok_or(Error::Overflow)?;
    Ok(parts)
}

/// Index of the largest weight, the lowest index among equal weights (`weights` is non-empty).
fn largest_weight_index(weights: &[i64]) -> usize {
    let mut best = 0;
    for (index, &weight) in weights.iter().enumerate() {
        if weight > weights[best] {
            best = index;
        }
    }
    best
}

fn validate_inputs(
    weights: &[i64],
    residue_index: Option<usize>,
    ranks_len: Option<usize>,
) -> Result<i128> {
    if weights.is_empty() {
        return Err(Error::EmptyInput);
    }
    if let Some(&weight) = weights.iter().find(|&&w| w < 0) {
        return Err(Error::InvalidWeight { weight });
    }
    if let Some(index) = residue_index
        && index >= weights.len()
    {
        return Err(Error::IndexOutOfBounds {
            index,
            len: weights.len(),
        });
    }
    if let Some(actual) = ranks_len
        && actual != weights.len()
    {
        return Err(Error::LengthMismatch {
            expected: weights.len(),
            actual,
        });
    }
    let weight_sum: i128 = weights.iter().map(|&w| w as i128).sum();
    if weight_sum == 0 {
        return Err(Error::DivisionByZero);
    }
    Ok(weight_sum)
}

fn initial_quotients(
    total: i64,
    weights: &[i64],
    weight_sum: i128,
) -> Result<(Vec<i64>, Vec<u128>, i128)> {
    let mut parts = Vec::with_capacity(weights.len());
    let mut remainders = Vec::with_capacity(weights.len());
    let mut allocated: i128 = 0;

    for &weight in weights {
        let product = (total as i128) * (weight as i128);
        let quotient = product / weight_sum;
        let rem = (product % weight_sum).unsigned_abs();
        parts.push(i64::try_from(quotient).map_err(|_| Error::Overflow)?);
        remainders.push(rem);
        allocated += quotient;
    }

    Ok((parts, remainders, allocated))
}

fn tie_cmp(a: usize, b: usize, weights: &[i64], policy: ResiduePolicy<'_>) -> Ordering {
    match policy {
        ResiduePolicy::LargestWeight => weights[b].cmp(&weights[a]).then_with(|| a.cmp(&b)),
        ResiduePolicy::Index(start) => {
            let len = weights.len();
            let dist_a = (a + len - start) % len;
            let dist_b = (b + len - start) % len;
            dist_a.cmp(&dist_b)
        }
        ResiduePolicy::Ranked(ranks) => ranks[a].cmp(&ranks[b]).then_with(|| a.cmp(&b)),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case(100, &[1, 1, 1], ResiduePolicy::LargestWeight, vec![34, 33, 33])]
    #[case(100, &[1, 1, 1], ResiduePolicy::Index(2), vec![33, 33, 34])]
    #[case(10, &[1, 1, 1, 1, 1, 1, 1], ResiduePolicy::LargestWeight, vec![2, 2, 2, 1, 1, 1, 1])]
    #[case(10, &[1, 1, 1, 1, 1, 1, 1], ResiduePolicy::Index(5), vec![2, 1, 1, 1, 1, 2, 2])]
    #[case(-10, &[1, 1, 1], ResiduePolicy::LargestWeight, vec![-4, -3, -3])]
    #[case(7, &[0, 9, 0], ResiduePolicy::Index(0), vec![0, 7, 0])]
    #[case(100, &[1, 1, 1], ResiduePolicy::Ranked(&[30, 10, 20]), vec![33, 34, 33])]
    #[case(5, &[1, 1, 1], ResiduePolicy::Ranked(&[30, 10, 20]), vec![1, 2, 2])]
    #[case(100, &[1, 1, 1], ResiduePolicy::Ranked(&[5, 5, 5]), vec![34, 33, 33])]
    #[case(10, &[1, 1, 1, 1], ResiduePolicy::Ranked(&[20, 10, 10, 5]), vec![2, 3, 2, 3])]
    #[case(10, &[1, 2, 3], ResiduePolicy::Ranked(&[100, 10, 1]), vec![2, 3, 5])]
    #[case(7, &[1, 2, 2, 1], ResiduePolicy::Ranked(&[0, 30, 10, 0]), vec![1, 2, 3, 1])]
    #[case(-10, &[1, 1, 1], ResiduePolicy::Ranked(&[30, 10, 20]), vec![-3, -4, -3])]
    #[case(-5, &[1, 1, 1], ResiduePolicy::Ranked(&[30, 10, 20]), vec![-1, -2, -2])]
    fn splits_with_largest_remainder_and_policy(
        #[case] total: i64,
        #[case] weights: &[i64],
        #[case] policy: ResiduePolicy<'_>,
        #[case] expected: Vec<i64>,
    ) {
        assert_eq!(allocate(total, weights, policy), Ok(expected));
    }

    #[rstest]
    #[case(&[], ResiduePolicy::LargestWeight, Error::EmptyInput)]
    #[case(&[], ResiduePolicy::Ranked(&[1]), Error::EmptyInput)]
    #[case(&[-1, 2], ResiduePolicy::LargestWeight, Error::InvalidWeight { weight: -1 })]
    #[case(&[-1, 2], ResiduePolicy::Ranked(&[1]), Error::InvalidWeight { weight: -1 })]
    #[case(&[0, 0], ResiduePolicy::LargestWeight, Error::DivisionByZero)]
    #[case(&[1, 1], ResiduePolicy::Index(2), Error::IndexOutOfBounds { index: 2, len: 2 })]
    #[case(&[1, 1], ResiduePolicy::Ranked(&[1]), Error::LengthMismatch { expected: 2, actual: 1 })]
    #[case(&[1, 1], ResiduePolicy::Ranked(&[1, 2, 3]), Error::LengthMismatch { expected: 2, actual: 3 })]
    #[case(&[1, 1], ResiduePolicy::Ranked(&[]), Error::LengthMismatch { expected: 2, actual: 0 })]
    #[case(&[0, 0], ResiduePolicy::Ranked(&[1]), Error::LengthMismatch { expected: 2, actual: 1 })]
    fn rejects_invalid_inputs(
        #[case] weights: &[i64],
        #[case] policy: ResiduePolicy<'_>,
        #[case] expected: Error,
    ) {
        assert_eq!(allocate(10, weights, policy), Err(expected));
    }

    /// Runs both rules with the residue on the largest weight (`None`) or on an index.
    fn both_rules(
        total: i64,
        weights: &[i64],
        residue: Option<usize>,
    ) -> (Result<Vec<i64>>, Result<Vec<i64>>) {
        match residue {
            None => (
                allocate_half_even(total, weights, ResidueTarget::LargestWeight),
                allocate(total, weights, ResiduePolicy::LargestWeight),
            ),
            Some(index) => (
                allocate_half_even(total, weights, ResidueTarget::Index(index)),
                allocate(total, weights, ResiduePolicy::Index(index)),
            ),
        }
    }

    /// `allocate_half_even` puts the whole residue on the target; the `allocate` column
    /// pins the existing largest-remainder results for the same inputs, which must not change.
    #[rstest]
    #[case(100, &[1, 1, 1], None, vec![34, 33, 33], vec![34, 33, 33])]
    #[case(100, &[1, 1, 1], Some(2), vec![33, 33, 34], vec![33, 33, 34])]
    #[case(5, &[1, 1, 1], Some(0), vec![1, 2, 2], vec![2, 2, 1])]
    #[case(10, &[1, 1, 1, 1], None, vec![4, 2, 2, 2], vec![3, 3, 2, 2])]
    #[case(10, &[1, 3, 3], None, vec![1, 5, 4], vec![2, 4, 4])]
    #[case(-10, &[1, 1, 1], Some(0), vec![-4, -3, -3], vec![-4, -3, -3])]
    #[case(7, &[0, 9, 0], Some(0), vec![0, 7, 0], vec![0, 7, 0])]
    #[case(0, &[2, 5], Some(1), vec![0, 0], vec![0, 0])]
    fn half_even_beside_largest_remainder(
        #[case] total: i64,
        #[case] weights: &[i64],
        #[case] residue: Option<usize>,
        #[case] half_even: Vec<i64>,
        #[case] largest_remainder: Vec<i64>,
    ) {
        let expected = (Ok(half_even), Ok(largest_remainder));
        assert_eq!(both_rules(total, weights, residue), expected);
    }

    #[rstest]
    #[case(&[], None, Error::EmptyInput)]
    #[case(&[3, -1], Some(0), Error::InvalidWeight { weight: -1 })]
    #[case(&[0, 0, 0], Some(1), Error::DivisionByZero)]
    #[case(&[1, 1, 1], Some(3), Error::IndexOutOfBounds { index: 3, len: 3 })]
    fn both_rules_reject_the_same_inputs(
        #[case] weights: &[i64],
        #[case] residue: Option<usize>,
        #[case] error: Error,
    ) {
        let (half_even, largest_remainder) = both_rules(10, weights, residue);
        assert_eq!(half_even, Err(error));
        assert_eq!(largest_remainder, Err(error));
    }

    #[rstest]
    #[case(i64::MAX, ResidueTarget::Index(0))]
    #[case(i64::MIN, ResidueTarget::LargestWeight)]
    fn half_even_extreme_totals_sum_exactly(#[case] total: i64, #[case] target: ResidueTarget) {
        let parts = allocate_half_even(total, &[i64::MAX, 1, i64::MAX], target);
        let sum = parts.map(|p| p.iter().map(|&v| v as i128).sum::<i128>());
        assert_eq!(sum, Ok(total as i128));
    }

    #[test]
    fn extreme_totals_still_sum_exactly() {
        let parts = allocate(i64::MAX, &[i64::MAX, i64::MAX], ResiduePolicy::Index(0));
        assert_eq!(parts.as_ref().map(Vec::len), Ok(2));
        if let Ok(parts) = parts {
            let sum: i128 = parts.iter().map(|&p| p as i128).sum();
            assert_eq!(sum, i64::MAX as i128);
        }
    }
}
