//! Property-based tests for allocation conservation, half-even rounding, and balance netting.

use std::collections::BTreeMap;

use fair_split::{
    BPS_SCALE, Bps, Error, Ppm, ResiduePolicy, ResidueTarget, Result, Scale, allocate,
    allocate_half_even, check_zero_sum, netting, proportional_release, round_half_even,
    smallest_clearing_amount,
};
use proptest::prelude::*;

fn nonzero_denom() -> impl Strategy<Value = i128> {
    prop_oneof![1_i128..=1_000_000, -1_000_000_i128..=-1]
}

fn total_and_weights() -> impl Strategy<Value = (i64, Vec<i64>)> {
    (
        -1_000_000_000_i64..=1_000_000_000_i64,
        prop::collection::vec(0_i64..=100_000, 1..=20),
    )
        .prop_filter("at least one positive weight", |(_, w)| {
            w.iter().any(|&x| x > 0)
        })
}

fn allocation_case() -> impl Strategy<Value = (i64, Vec<i64>, usize, Vec<u32>)> {
    total_and_weights().prop_flat_map(|(total, weights)| {
        let len = weights.len();
        let ranks = prop::collection::vec(prop_oneof![0_u32..=5, any::<u32>()], len);
        (Just(total), Just(weights), 0..len, ranks)
    })
}

fn ranked_permutation_case() -> impl Strategy<Value = (i64, Vec<i64>, Vec<u32>, Vec<usize>)> {
    total_and_weights().prop_flat_map(|(total, weights)| {
        let len = weights.len();
        let ranks = prop::collection::hash_set(any::<u32>(), len)
            .prop_map(|s| s.into_iter().collect::<Vec<_>>())
            .prop_shuffle();
        let perm = Just((0..len).collect::<Vec<_>>()).prop_shuffle();
        (Just(total), Just(weights), ranks, perm)
    })
}

fn assert_allocation_invariants(
    total: i64,
    weights: &[i64],
    parts: &[i64],
) -> std::result::Result<(), TestCaseError> {
    let weight_sum: i128 = weights.iter().map(|&w| w as i128).sum();
    prop_assert_eq!(parts.len(), weights.len());

    let part_sum: i128 = parts.iter().map(|&p| p as i128).sum();
    prop_assert_eq!(part_sum, total as i128);

    for (&part, &weight) in parts.iter().zip(weights) {
        if weight == 0 {
            prop_assert_eq!(part, 0);
        }
        // Quota rule: |part - total * weight / weight_sum| < 1
        let diff = (part as i128) * weight_sum - (total as i128) * (weight as i128);
        prop_assert!(diff.abs() < weight_sum);
    }
    Ok(())
}

fn zero_sum_balances() -> impl Strategy<Value = Vec<(u16, i64)>> {
    prop::collection::vec(-1_000_000_i64..=1_000_000_i64, 1..=25).prop_map(|head| {
        let sum: i64 = head.iter().sum();
        let mut pairs: Vec<(u16, i64)> = head
            .into_iter()
            .enumerate()
            .map(|(i, bal)| (i as u16, bal))
            .collect();
        pairs.push((pairs.len() as u16, -sum));
        pairs
    })
}

fn release_case() -> impl Strategy<Value = (i64, i64, Vec<i64>, bool)> {
    (
        -1_000_000_000_i64..=1_000_000_000_i64,
        prop::collection::vec(0_i64..=100_000, 0..=20),
        prop::bool::ANY,
        1_i64..=100_000,
    )
        .prop_filter("positive base", |(_, incs, complete, _)| {
            !*complete || incs.iter().any(|&x| x > 0)
        })
        .prop_map(|(total, increments, complete, slack)| {
            let sum: i64 = increments.iter().sum();
            let base = if complete { sum } else { sum + slack };
            (total, base, increments, complete)
        })
}

fn clearing_case() -> impl Strategy<Value = (i64, i64, i64, u32)> {
    let balance = prop_oneof![
        1_i64..=5_000,
        1_i64..=1_000_000_000_000,
        1_i64..=i64::MAX / 4
    ];
    (balance, 0_i64..=2_000, 1_000_i64..=10_000, 1_u32..=120)
}

/// The definition of clearing, step by step, without the early exit of the library.
fn balance_after(balance: i64, ratio: i64, scale: i64, steps: u32, amount: i64) -> Result<i128> {
    let mut current = i128::from(balance);
    for _ in 0..steps {
        if current <= 0 {
            break;
        }
        let growth = round_half_even(current * i128::from(ratio), i128::from(scale))?;
        current += i128::from(growth) - i128::from(amount);
    }
    Ok(current)
}

fn check_floor_and_half_even(
    floor_res: Result<i64>,
    half_res: Result<i64>,
) -> std::result::Result<(), TestCaseError> {
    let floored = floor_res.map_err(|e| TestCaseError::fail(e.to_string()))?;
    let half_even = half_res.map_err(|e| TestCaseError::fail(e.to_string()))?;
    prop_assert!(floored <= half_even);
    prop_assert!(i128::from(half_even) <= i128::from(floored) + 1);
    Ok(())
}

proptest! {
    #[test]
    fn allocation_parts_sum_to_total((total, weights, idx, ranks) in allocation_case()) {
        for policy in [
            ResiduePolicy::LargestWeight,
            ResiduePolicy::Index(idx),
            ResiduePolicy::Ranked(&ranks),
        ] {
            let parts = allocate(total, &weights, policy).map_err(|e| TestCaseError::fail(e.to_string()))?;
            assert_allocation_invariants(total, &weights, &parts)?;
        }
    }

    #[test]
    fn ranked_allocation_is_permutation_invariant(
        (total, weights, ranks, perm) in ranked_permutation_case()
    ) {
        let orig_out = allocate(total, &weights, ResiduePolicy::Ranked(&ranks))
            .map_err(|e| TestCaseError::fail(e.to_string()))?;
        let perm_weights: Vec<i64> = perm.iter().map(|&p| weights[p]).collect();
        let perm_ranks: Vec<u32> = perm.iter().map(|&p| ranks[p]).collect();
        let perm_out = allocate(total, &perm_weights, ResiduePolicy::Ranked(&perm_ranks))
            .map_err(|e| TestCaseError::fail(e.to_string()))?;

        for (i, &p) in perm.iter().enumerate() {
            prop_assert_eq!(perm_out[i], orig_out[p]);
        }
    }

    #[test]
    fn half_even_allocation_sums_to_total((total, weights, idx, _ranks) in allocation_case()) {
        let weight_sum: i128 = weights.iter().map(|&w| w as i128).sum();
        let largest = weights
            .iter()
            .enumerate()
            .fold(0, |best, (i, &w)| if w > weights[best] { i } else { best });
        for (target, target_index) in [
            (ResidueTarget::LargestWeight, largest),
            (ResidueTarget::Index(idx), idx),
        ] {
            let parts = allocate_half_even(total, &weights, target)
                .map_err(|e| TestCaseError::fail(e.to_string()))?;
            prop_assert_eq!(parts.len(), weights.len());
            prop_assert_eq!(parts.iter().map(|&p| p as i128).sum::<i128>(), total as i128);

            // Every share but the target keeps its half-even value: within half a unit.
            for (i, (&part, &weight)) in parts.iter().zip(&weights).enumerate() {
                if i != target_index {
                    let diff = (part as i128) * weight_sum - (total as i128) * (weight as i128);
                    prop_assert!(diff.abs() * 2 <= weight_sum);
                }
            }
        }
    }

    #[test]
    fn rounding_is_half_even(num in -1_000_000_000_i128..=1_000_000_000_i128, den in nonzero_denom()) {
        let rounded = round_half_even(num, den).map_err(|e| TestCaseError::fail(e.to_string()))?;
        let error_twice = ((rounded as i128) * den - num).abs() * 2;
        let abs_den = den.abs();

        // Distance to exact rational is at most 0.5.
        prop_assert!(error_twice <= abs_den);

        // Exact half ties always round to an even integer.
        if error_twice == abs_den {
            prop_assert_eq!(rounded % 2, 0);
        }
    }

    #[test]
    fn rounding_exact_halves_always_even(
        k in -1_000_000_i128..=1_000_000_i128,
        half_den in 1_i128..=10_000,
    ) {
        let den = half_den * 2;
        let num = k * den + half_den;
        let rounded = round_half_even(num, den).map_err(|e| TestCaseError::fail(e.to_string()))?;
        prop_assert_eq!(rounded % 2, 0);
        prop_assert!(((rounded as i128) - k).abs() <= 1);
    }

    #[test]
    fn netting_conserves_balances(balances in zero_sum_balances()) {
        let raw_values: Vec<i64> = balances.iter().map(|&(_, b)| b).collect();
        check_zero_sum(&raw_values).map_err(|e| TestCaseError::fail(e.to_string()))?;

        let transfers = netting::settle(balances.clone())
            .map_err(|e| TestCaseError::fail(e.to_string()))?;

        let mut net: BTreeMap<u16, i128> = BTreeMap::new();
        for (party, bal) in &balances {
            *net.entry(*party).or_insert(0) += *bal as i128;
        }
        let active_parties = net.values().filter(|&&b| b != 0).count();
        if active_parties == 0 {
            prop_assert!(transfers.is_empty());
        } else {
            prop_assert!(transfers.len() < active_parties);
        }

        for t in &transfers {
            prop_assert!(t.value > 0);
            prop_assert_ne!(t.from, t.to);
            *net.entry(t.from).or_insert(0) += t.value as i128;
            *net.entry(t.to).or_insert(0) -= t.value as i128;
        }

        for remaining in net.values() {
            prop_assert_eq!(*remaining, 0);
        }
    }

    #[test]
    fn proportional_release_is_cumulative_monotone_and_exact(
        (total, base, increments, complete) in release_case()
    ) {
        let released = proportional_release(total, base, &increments)
            .map_err(|e| TestCaseError::fail(e.to_string()))?;
        prop_assert_eq!(released.len(), increments.len());

        let mut cum_inc: i128 = 0;
        let mut cum_rel: i128 = 0;
        let mut prev_rel: i128 = 0;

        for (&inc, &rel) in increments.iter().zip(&released) {
            cum_inc += inc as i128;
            cum_rel += rel as i128;

            let expected_cum = round_half_even((total as i128) * cum_inc, base as i128)
                .map_err(|e| TestCaseError::fail(e.to_string()))?;
            prop_assert_eq!(cum_rel, expected_cum as i128);

            if total >= 0 {
                prop_assert!(cum_rel >= prev_rel);
            } else {
                prop_assert!(cum_rel <= prev_rel);
            }
            prop_assert!(cum_rel.unsigned_abs() <= total.unsigned_abs() as u128);
            prev_rel = cum_rel;
        }

        if complete {
            prop_assert_eq!(cum_rel, total as i128);
        }
    }

    #[test]
    fn clearing_amount_is_the_smallest_that_clears(
        (balance, ratio, scale, steps) in clearing_case(),
        extra in 0_i64..=1_000_000,
    ) {
        let amount = Scale::new(scale)
            .and_then(|s| smallest_clearing_amount(balance, ratio, s, steps))
            .map_err(|e| TestCaseError::fail(e.to_string()))?;

        let larger = balance_after(balance, ratio, scale, steps, amount + extra);
        prop_assert!(larger.is_ok_and(|left| left <= 0));
        // One unit less leaves a balance, or grows it out of range.
        let smaller = balance_after(balance, ratio, scale, steps, amount - 1);
        prop_assert!(smaller.is_ok_and(|left| left > 0) || matches!(smaller, Err(Error::Overflow)));
    }

    #[test]
    fn clearing_amount_without_growth_is_the_quotient_rounded_up(
        balance in 1_i64..=i64::MAX,
        steps in 1_u32..=1_000,
    ) {
        let expected = i128::from(balance).div_euclid(i128::from(steps))
            + i128::from(balance % i64::from(steps) != 0);
        let amount = smallest_clearing_amount(balance, 0, Scale::UNITY, steps);
        prop_assert_eq!(amount.map(i128::from), Ok(expected));
    }

    #[test]
    fn bps_floor_and_half_even_bounds(
        amount in 0_i64..=i64::MAX,
        raw_bps in 0_u32..=BPS_SCALE,
    ) {
        let bps = Bps::new(raw_bps).map_err(|e| TestCaseError::fail(e.to_string()))?;
        check_floor_and_half_even(bps.apply_floor(amount), bps.apply_half_even(amount))?;
    }

    #[test]
    fn ppm_floor_and_half_even_bounds(
        amount in 0_i64..=1_000_000_000_i64,
        raw_ppm in 0_u32..=10_000_000_u32,
    ) {
        let ppm = Ppm::new(raw_ppm);
        check_floor_and_half_even(ppm.apply_floor(amount), ppm.apply_half_even(amount))?;
    }

    #[test]
    fn ppm_extreme_inputs_return_overflow_without_panicking(
        amount in any::<i64>(),
        raw_ppm in any::<u32>(),
    ) {
        let ppm = Ppm::new(raw_ppm);
        let floor_res: Result<i64> = ppm.apply_floor(amount);
        let half_res: Result<i64> = ppm.apply_half_even(amount);
        prop_assert!(matches!(floor_res, Ok(_) | Err(Error::Overflow)));
        prop_assert!(matches!(half_res, Ok(_) | Err(Error::Overflow)));
        if amount >= 0 && floor_res.is_ok() && half_res.is_ok() {
            check_floor_and_half_even(floor_res, half_res)?;
        }
    }
}

#[cfg(feature = "serde")]
#[test]
fn serde_roundtrip_and_validation() {
    use fair_split::{Rate, Scale, Scaled, netting::Transfer};

    let scale = Scale::TEN_THOUSAND;
    let json = serde_json::to_string(&scale);
    assert_eq!(json.as_deref().ok(), Some("10000"));
    assert_eq!(serde_json::from_str::<Scale>("10000").ok(), Some(scale));
    assert!(serde_json::from_str::<Scale>("0").is_err());

    let rate = Rate::new(150);
    if let Ok(r) = rate {
        assert_eq!(serde_json::from_str::<Rate>("150").ok(), Some(r));
    }
    assert!(serde_json::from_str::<Rate>("-5").is_err());

    if let Ok(s) = Scaled::<100>::new(42) {
        assert_eq!(serde_json::from_str::<Scaled<100>>("42").ok(), Some(s));
    }
    assert!(serde_json::from_str::<Scaled<0>>("42").is_err());

    let transfer = Transfer {
        from: "a".to_owned(),
        to: "b".to_owned(),
        value: 10,
    };
    if let Ok(encoded) = serde_json::to_string(&transfer) {
        assert_eq!(
            serde_json::from_str::<Transfer<String>>(&encoded).ok(),
            Some(transfer)
        );
    }

    for err in [
        Error::NonZeroSum { sum: 5 },
        Error::InvalidBase { base: 0 },
        Error::InvalidIncrement { increment: -1 },
        Error::IncrementsExceedBase { sum: 12, base: 10 },
    ] {
        if let Ok(encoded) = serde_json::to_string(&err) {
            assert_eq!(serde_json::from_str::<Error>(&encoded).ok(), Some(err));
        }
    }
}

#[cfg(feature = "serde")]
#[test]
fn serde_bps_and_ppm_roundtrip_and_validation() {
    let bps = Bps::new(150);
    assert_eq!(
        bps.ok()
            .and_then(|b| serde_json::to_string(&b).ok())
            .as_deref(),
        Some("150")
    );
    assert_eq!(serde_json::from_str::<Bps>("150").ok(), bps.ok());
    assert!(serde_json::from_str::<Bps>("10001").is_err());
    assert!(serde_json::from_str::<Bps>("-1").is_err());

    let ppm = Ppm::new(2_000_000);
    assert_eq!(serde_json::to_string(&ppm).as_deref().ok(), Some("2000000"));
    assert_eq!(serde_json::from_str::<Ppm>("2000000").ok(), Some(ppm));

    for variant in [
        Error::InvalidBps { value: 10_001 },
        Error::SumNotWhole { sum: 9_999 },
    ] {
        let encoded = serde_json::to_string(&variant).ok();
        assert_eq!(
            encoded
                .as_deref()
                .and_then(|s| serde_json::from_str::<Error>(s).ok()),
            Some(variant)
        );
    }
}
