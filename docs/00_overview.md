# Architecture & Mathematical Overview

`fair-split` provides exact fixed-point integer arithmetic, deterministic proportional allocation, conservation verification, and pairwise balance netting without floating-point representation or database dependencies.

## Design Invariants

1. **No Floating-Point Arithmetic:** All quantities, scales, ratios, rates, and balances are represented as signed integers (`i64` / `i32`).
2. **128-bit Intermediate Precision:** Multiplications, divisions, rescalings, and conservation sums are computed in `i128` (and `u128` for remainder comparisons) before converting back to `i64`.
3. **Panic-Free Library Code:** No `unwrap`, `expect`, or `panic` calls appear in library code. Out-of-range scales, zero divisors, negative weights, overflow, and non-zero conservation sums return explicit `fair_split::Error` variants.
4. **Determinism:** All operations depend solely on their inputs and produce identical results across platforms and runs.

## Module Breakdown

| Module | Responsibility | Key Types / Functions |
|---|---|---|
| `round` | Unbiased half-even (banker's) rounding integer division | `round_half_even` |
| `scale` | Configurable fixed-point scales, rescaling, and ratio multiplication | `Scale`, `Scaled<const SCALE: i64>`, `rescale`, `mul_ratio`, `scaled_mul`, `scaled_div` |
| `rate` | Non-negative rates in parts per ten thousand (`0..=1_000_000`), basis points (`0..=10_000`), and parts per million | `Rate`, `apply_rate`, `RATE_SCALE`, `MAX_RATE`, `Bps`, `BPS_SCALE`, `Ppm`, `PPM_SCALE`, `check_sum_to_whole` |
| `allocate` | Proportional allocation with exact sum conservation: largest remainder, or half-even with one residue share | `allocate`, `ResiduePolicy`, `allocate_half_even`, `ResidueTarget` |
| `release` | Cumulative proportional release of a total across partial increments | `proportional_release` |
| `clearing` | Smallest constant amount that clears a growing balance in a given number of steps | `smallest_clearing_amount` |
| `conserve` | Checked zero-sum conservation verification | `check_zero_sum` |
| `netting` | Pairwise transfers settling zero-sum balances, at most `n - 1` | `Transfer<P>`, `settle`, `settle_refs` |
| `error` | Mathematical error enum and `Result<T>` alias | `Error`, `Result` |

## Rounding & Allocation Guarantees

- **Half-Even Rounding:** For `round_half_even(numerator, denominator)`, ties where `2 * |remainder| == |denominator|` round toward the nearest even integer.
- **Basis Points & Parts per Million:** `Bps` validates values in `0..=10_000` (`BPS_SCALE`) and `check_sum_to_whole` verifies that a `&[Bps]` slice sums to `10_000` (returning `Error::SumNotWhole { sum }` otherwise). `Ppm` represents unbounded `u32` parts per million (`PPM_SCALE = 1_000_000`). Both provide `apply_floor` (Euclidean floor in `i128`) and `apply_half_even` (`round_half_even` in `i128`), returning `Error::Overflow` if the result exceeds `i64`.
- **Exact Sum & Quota Rule:** For `allocate(total, weights, policy)` with `W = ∑ weights > 0`, the returned parts satisfy `∑ parts == total` and every part satisfies `|part_i - total * weight_i / W| < 1`. Any share with `weight_i == 0` receives `0`. Remainder ties resolve by `ResiduePolicy::LargestWeight`, `ResiduePolicy::Index(start)`, or `ResiduePolicy::Ranked(ranks)` (ascending caller-supplied rank, then lowest index).
- **Half-Even Allocation with One Residue Share:** For `allocate_half_even(total, weights, target)` with `W = ∑ weights > 0`, the returned parts satisfy `∑ parts == total`; every share except the target equals `round_half_even(total * weight_i / W)`, so `|part_i - total * weight_i / W| <= 1/2`; the target absorbs the whole residue. The rule differs from `allocate`: `5` over `[1, 1, 1]` with the residue on index `0` is `[1, 2, 2]` here and `[2, 2, 1]` from `allocate` with `ResiduePolicy::Index(0)`.
- **Constant Clearing Amount:** For `smallest_clearing_amount(balance, ratio, ratio_scale, steps)` with `ratio >= 0`, repeating `balance + round_half_even(balance * ratio, ratio_scale) - amount` reaches zero or below within `steps` steps; every larger amount does too, and `amount - 1` does not.
- **Cumulative Proportional Release:** For `proportional_release(total, base, increments)` with `base > 0`, `increments >= 0`, and `∑ increments <= base`, the cumulative release after prefix sum `s` equals `round_half_even(total * s, base)`, is monotone, never exceeds `|total|`, and sums to `total` exactly when `∑ increments == base`.
- **Balance Conservation in Netting:** For zero-sum signed balances across `n` non-zero parties, `netting::settle` produces at most `n - 1` strictly positive transfers (`from != to`) whose application reduces every party's net balance to `0`. The greedy matching does not guarantee the smallest possible number: `[4, 3, -2, -2, -3]` takes 4 transfers, although 3 are enough.

## Further Reading

- [Allocation extensions: ranked tie-break, rate helpers, proportional release](01_allocation_extensions.md) (requirement draft)
