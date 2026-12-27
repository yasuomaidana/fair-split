# Changelog

All notable changes to `fair-split` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `smallest_clearing_amount(balance, ratio, ratio_scale, steps)`: the smallest whole amount that brings a balance to zero or below in `steps` steps, when each step adds `round_half_even(balance * ratio, ratio_scale)` and subtracts the amount. It reuses the existing `Error` variants.

## [0.2.0] - 2026-12-24

Breaking for 0.x: `Error` and `ResiduePolicy` gained variants and `ResiduePolicy` gained a lifetime, so downstream exhaustive `match` expressions and struct fields naming `ResiduePolicy` need updates (details under Changed).

### Added
- `ResiduePolicy::Ranked(&[u32])`: break remainder ties by ascending caller-supplied rank, then lowest index.
- `Error::LengthMismatch`, returned when the rank slice length differs from the weight count.
- `proportional_release`: splits `total` across partial increments measured against `base`, so the running release equals `round_half_even(total * cumulative / base)` and the parts sum exactly to `total` once the increments cover `base`.
- `Error::InvalidBase`, `Error::InvalidIncrement` and `Error::IncrementsExceedBase`.
- `Bps` (`0..=10_000`, validated, also on deserialize) and `Ppm` (unbounded `u32` parts per million) with `apply_floor` (Euclidean floor) and `apply_half_even`, plus `BPS_SCALE`, `PPM_SCALE` and `check_sum_to_whole(&[Bps])`. Results that exceed `i64` return `Error::Overflow`; `Rate` and `apply_rate` are unchanged.
- `Error::InvalidBps` and `Error::SumNotWhole`.

### Changed (breaking, 0.x minor)
- `ResiduePolicy` now carries a lifetime (`ResiduePolicy<'a>`) because `Ranked` borrows its ranks. Code that names the type in a struct field must add the lifetime.
- `ResiduePolicy` no longer implements `Deserialize` (it still implements `Serialize`), as a borrowed slice cannot be deserialized.
- New variants on the exhaustive `ResiduePolicy` and `Error` enums (`Ranked`, `LengthMismatch`, `InvalidBase`, `InvalidIncrement`, `IncrementsExceedBase`, `InvalidBps`, `SumNotWhole`) break exhaustive `match` expressions downstream.
- `allocate` results for `LargestWeight` and `Index` are unchanged.

## [0.1.1] - 2026-11-29

First release on crates.io (0.1.0 was only ever used internally, as a git dependency).

### Added
- Crate metadata for crates.io: `repository` and `documentation`.
- `allocate_half_even` and `ResidueTarget` (`LargestWeight`, `Index`): rounds each part half-even and gives the whole rounding residue to one chosen share. `allocate` and its results are unchanged.
- Tests pinning the range of `Rate` (`0..=1_000_000`) and the results of `apply_rate` at and above `10_000`.

## [0.1.0] - 2026-11-14

### Added
- `round_half_even`: checked `i128` division into `i64` using round-half-to-even tie-breaking.
- `Scale` and `Scaled<const SCALE: i64>` with `i128` intermediates, `rescale`, `scaled_mul`, `scaled_div`, and `mul_ratio`.
- `Rate` and `apply_rate` for non-negative rates expressed in parts per ten thousand (`0..=1_000_000`).
- `allocate` and `ResiduePolicy` (`LargestWeight`, `Index`) implementing deterministic largest-remainder proportional allocation.
- `check_zero_sum` for checked zero-sum conservation verification over signed `i64` sequences.
- `netting::settle`, `netting::settle_refs`, and `netting::Transfer<P>` for deterministic minimal pairwise settlement generic over party key `P: Ord + Clone`.
- Optional `serde` feature for serialization and validated deserialization.
- Property-based tests (`proptest`) and parameterized unit tests (`rstest`).
