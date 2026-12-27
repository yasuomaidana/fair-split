# Allocation Extensions

## 1. Purpose

This document specifies small additions for callers that split integer amounts under their own rules: a tie-break order supplied by the caller, basis-point helpers, proportional release of a total across partial events, half-even allocation with one residue share, and the constant amount that clears a growing balance. Each one states the requirement, its acceptance criteria and whether it is implemented.

## 2. Assessment of the Current Implementation

1. `allocate(total, weights, policy)` breaks remainder ties by `ResiduePolicy::LargestWeight` or `ResiduePolicy::Index(start)` (`src/allocate.rs`). A caller that must break ties by a stable external key (an ordering that matches neither slice order nor weight) has to permute its inputs and undo the permutation afterwards.
2. `Rate` applies a signed rate, but there is no basis-point type, no floor mode, and no validator for "weights sum to exactly 10 000".
3. Releasing a total in proportion to a sequence of partial amounts (the last partial must take the remainder so the released sum equals the total exactly) has to be hand-written by each consumer.

## 3. Requirements

| ID | Priority | Requirement |
|---|---|---|
| `ALLOC-1` | high | `ResiduePolicy::Ranked(&[u32])`: remainder units go to the largest remainders; ties resolve by ascending rank. **Implemented:** `ResiduePolicy::Ranked(&'a [u32])` |
| `ALLOC-2` | medium | `Bps` newtype (0–10 000) and `Ppm` newtype (parts per million) with `apply_floor`, `apply_half_even`, and `check_sum_to_whole(&[Bps])`. **Implemented:** `Bps`, `Ppm`, and `check_sum_to_whole` (`src/rate.rs`) |
| `ALLOC-3` | medium | Cumulative proportional release of a total across partial increments. **Implemented:** `proportional_release(total, base, increments) -> Result<Vec<i64>>` |
| `ALLOC-4` | high | Half-even allocation with the whole residue on one share. **Implemented:** `allocate_half_even(total, weights, ResidueTarget) -> Result<Vec<i64>>` |
| `ALLOC-5` | medium | Smallest constant amount that clears a growing balance in a given number of steps. **Implemented:** `smallest_clearing_amount(balance, ratio, ratio_scale, steps) -> Result<i64>` |

## 4. Specifications

### ALLOC-1: Caller-ranked tie-break

**Status:** implemented as `ResiduePolicy::Ranked(&'a [u32])` (`src/allocate.rs`) with `Error::LengthMismatch` (`src/error.rs`).

**Request:** Add a policy variant taking one rank per weight. Among shares with equal remainders, the lower rank receives the unit first. Ranks need not be contiguous; equal ranks fall back to lower index.

**Acceptance criteria:**
- For any input, parts sum to `total`.
- Permuting `(weight, rank)` pairs together permutes the output identically (the result does not depend on slice order).
- A rank slice of the wrong length returns an error; nothing panics.
- Existing policies are unchanged.

**Tests:** property test for sum and permutation invariance; unit cases for ties; error case.

### ALLOC-2: Basis-point helpers

**Status:** implemented as `Bps`, `Ppm`, and `check_sum_to_whole(&[Bps])` (`src/rate.rs`).

**Request:** A `Ppm` type for rates that basis points cannot express exactly enough (for example two thirds of 16 %), with the same two application functions. A `Bps` type that rejects values above 10 000, with floor and half-even application to an `i64` amount computed in `i128`, and a validator returning the found sum on failure.

**Acceptance criteria:**
- `apply_floor(x, bps) <= apply_half_even(x, bps) <= apply_floor(x, bps) + 1` for non-negative `x`.
- `check_sum_to_whole` accepts exactly the slices summing to 10 000 and reports the actual sum otherwise.
- Overflow returns an error.

**Note (range of the existing rate type):** the bounded `Bps` type is a new type beside the existing `Rate`. `Rate` keeps its range `0..=MAX_RATE` (`1_000_000` parts per ten thousand, that is up to `100.0x`), and `Rate::new`, `Rate::apply` and `apply_rate` keep their names, signatures and results; other callers apply rates above `10_000`. `tests/rate_range.rs` pins that range and the results of `apply_rate` at and above `10_000`, so an implementation of `ALLOC-2` that narrows `Rate` fails the tests.

### ALLOC-3: Proportional release

**Status:** implemented as `proportional_release(total, base, increments)` (`src/release.rs`).

**Request:** Given `total` (an amount to release), `base` (the amount against which progress is measured), and a sequence of non-negative `increments` whose sum is at most `base`, return one released amount per increment such that after increments summing to `s` the cumulative release equals `round_half_even(total * s / base)`, and equals `total` exactly when `s == base`.

**Acceptance criteria:**
- Cumulative release is monotone and never exceeds `|total|`.
- When increments sum to `base`, released amounts sum to `total` exactly, for any split of `base`.
- Increments summing above `base` return an error.

**Tests:** property tests over random splits; unit example: total 1600, base 11600, increments 5800 + 5800 → 800 + 800; increments 1 + 11599 → 0 + 1600.

### ALLOC-4: Half-even allocation with the whole residue on one share

**Status:** implemented as `allocate_half_even(total, weights, target)` with `ResidueTarget::{LargestWeight, Index(usize)}` (`src/allocate.rs`).

**Request:** Some callers must split a total so that every share but one is its exact proportional amount rounded half-even, and the one share (chosen by index, or the largest weight with the lowest index on ties) absorbs the whole rounding residue, so that the parts sum to the total. This is a different rule from `allocate`, which hands out the residue one unit at a time by largest remainder; a tie-break policy for `allocate` cannot express it. Example: `5` over `[1, 1, 1]` with the residue on index `0` is `[1, 2, 2]`; `allocate` with `ResiduePolicy::Index(0)` returns `[2, 2, 1]`.

**Acceptance criteria:**
- For any input, parts sum to `total`.
- Every share other than the target equals `round_half_even(total * weight / ∑weights)`.
- Empty weights, a negative weight, all-zero weights and a target index out of range return the same errors as `allocate`; nothing panics.
- `allocate` and `ResiduePolicy` are unchanged, and their results for the same inputs are unchanged.

**Tests:** unit cases side by side with `allocate` on the same inputs (`100` over three equal shares, `5` over three equal shares, `10` over four equal shares, `10` over `[1, 3, 3]`, negative totals, zero weights); a property test that parts sum to the total and every non-target share is within half a unit of its exact amount; error cases; `i64::MAX` and `i64::MIN` totals.

### ALLOC-5: Smallest constant amount that clears a growing balance

**Status:** implemented as `smallest_clearing_amount(balance, ratio, ratio_scale, steps)` (`src/clearing.rs`).

**Request:** Each step replaces `balance` by `balance + round_half_even(balance * ratio, ratio_scale) - amount`. Return the smallest non-negative whole `amount` for which the balance is zero or below after `steps` steps. A closed formula gives a fractional amount, and rounding it is not exact because every step rounds too: for `1000` at 1 % over 3 steps the formula gives 340.02, while `340` already clears.

**Acceptance criteria:**
- The result clears the balance, every larger amount does too, and one unit less does not.
- A balance of zero or below gives `0`; `ratio == 0` gives `balance / steps` rounded up.
- `steps == 0` with a positive balance returns `Error::DivisionByZero`; a negative ratio returns `Error::InvalidIncrement`; a result above `i64::MAX` returns `Error::Overflow`. An intermediate value above `i64::MAX` is not an error when the result fits.
- Existing functions and error variants are unchanged; nothing panics.

**Tests:** property tests against a step-by-step simulation; unit cases for each edge above and at the `i64` limits.

**Out of scope:** the list of intermediate balances, the overshoot of the last step, and ratios that change between steps.

## 5. Considered and Not Needed

- **Netting that rejects positions not summing to zero.** `netting::settle` and `netting::settle_refs` already return `Error::NonZeroSum { sum }` when the balances do not sum to zero and produce no transfers in that case (`src/netting.rs`, test `rejects_non_zero_balances`). A caller that must treat such positions as a fault only has to propagate that error; no new entry point is required.
