# Allocation Extensions

## 1. Purpose

This document specifies three small additions for callers that split integer amounts under their own rules: a tie-break order supplied by the caller, basis-point helpers, and proportional release of a total across partial events. No tickets exist for these yet; this is the requirement and its acceptance criteria.

## 2. Assessment of the Current Implementation

1. `allocate(total, weights, policy)` breaks remainder ties by `ResiduePolicy::LargestWeight` or `ResiduePolicy::Index(start)` (`src/allocate.rs`). A caller that must break ties by a stable external key (an ordering that matches neither slice order nor weight) has to permute its inputs and undo the permutation afterwards.
2. `Rate` applies a signed rate, but there is no basis-point type, no floor mode, and no validator for "weights sum to exactly 10 000".
3. Releasing a total in proportion to a sequence of partial amounts (the last partial must take the remainder so the released sum equals the total exactly) has to be hand-written by each consumer.

## 3. Requirements

| ID | Priority | Requirement |
|---|---|---|
| `ALLOC-1` | high | `ResiduePolicy::Ranked(&[u32])`: remainder units go to the largest remainders; ties resolve by ascending rank |
| `ALLOC-2` | medium | `Bps` newtype (0–10 000) and `Ppm` newtype (parts per million) with `apply_floor`, `apply_half_even`, and `check_sum_to_whole(&[Bps])` |
| `ALLOC-3` | medium | `proportional_release(total, base, increments) -> Vec<i64>`: cumulative, exact at completion |

## 4. Specifications

### ALLOC-1: Caller-ranked tie-break

**Request:** Add a policy variant taking one rank per weight. Among shares with equal remainders, the lower rank receives the unit first. Ranks need not be contiguous; equal ranks fall back to lower index.

**Acceptance criteria:**
- For any input, parts sum to `total`.
- Permuting `(weight, rank)` pairs together permutes the output identically (the result does not depend on slice order).
- A rank slice of the wrong length returns an error; nothing panics.
- Existing policies are unchanged.

**Tests:** property test for sum and permutation invariance; unit cases for ties; error case.

### ALLOC-2: Basis-point helpers

**Request:** A `Ppm` type for rates that basis points cannot express exactly enough (for example two thirds of 16 %), with the same two application functions. A `Bps` type that rejects values above 10 000, with floor and half-even application to an `i64` amount computed in `i128`, and a validator returning the found sum on failure.

**Acceptance criteria:**
- `apply_floor(x, bps) <= apply_half_even(x, bps) <= apply_floor(x, bps) + 1` for non-negative `x`.
- `check_sum_to_whole` accepts exactly the slices summing to 10 000 and reports the actual sum otherwise.
- Overflow returns an error.

### ALLOC-3: Proportional release

**Request:** Given `total` (an amount to release), `base` (the amount against which progress is measured), and a sequence of positive `increments` whose sum is at most `base`, return one released amount per increment such that after increments summing to `s` the cumulative release equals `round_half_even(total * s / base)`, and equals `total` exactly when `s == base`.

**Acceptance criteria:**
- Cumulative release is monotone and never exceeds `|total|`.
- When increments sum to `base`, released amounts sum to `total` exactly, for any split of `base`.
- Increments summing above `base` return an error.

**Tests:** property tests over random splits; unit example: total 1600, base 11600, increments 5800 + 5800 → 800 + 800; increments 1 + 11599 → 0 + 1600.
