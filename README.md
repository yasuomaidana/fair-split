# fair-split

A small, dependency-light Rust crate for exact scaled-integer arithmetic, half-even (banker's) rounding, largest-remainder proportional allocation, zero-sum conservation checks, and pairwise balance netting.

## Features

- **Zero required runtime dependencies** (`serde` support is optional via the `serde` feature).
- **No panics in library code**: all arithmetic uses `i128` intermediates and checked conversions returning `Result<T, fair_split::Error>`.
- **Configurable scale**: compile-time `Scaled<const SCALE: i64>` values and runtime `Scale` factors (`rescale`, `scaled_mul`, `scaled_div`, `mul_ratio`).
- **Half-even rounding**: `round_half_even` divides `i128` numerators by `i128` denominators with round-half-to-even tie-breaking.
- **Rates in parts per ten thousand**: `Rate` (`0..=1_000_000`, where `10_000` equals `1.0`) and `apply_rate`.
- **Basis points and parts per million**: `Bps` (`0..=10_000`), `Ppm` (parts per million, unbounded `u32`), `apply_floor`, `apply_half_even`, and `check_sum_to_whole`.
- **Largest-remainder allocation**: `allocate` splits a total proportionally across non-negative weights so that the resulting parts always sum exactly to the total, with a configurable `ResiduePolicy` (`LargestWeight`, `Index`, or `Ranked`).
- **Half-even allocation with one residue share**: `allocate_half_even` rounds each part half-even and gives the whole rounding residue to one share chosen by `ResidueTarget` (`LargestWeight` or `Index`).
- **Cumulative proportional release**: `proportional_release` releases a total across non-negative increments against a base, matching `round_half_even(total * prefix_sum, base)` at every step and conserving the total exactly upon completion.
- **Constant amount that clears a growing balance**: `smallest_clearing_amount` returns the smallest whole amount that brings a balance to zero or below in a given number of steps, exact for half-even growth at every step.
- **Conservation checks**: `check_zero_sum` verifies signed sequences sum to zero in `i128` precision.
- **Pairwise balance netting**: `netting::settle` and `netting::settle_refs` settle zero-sum balances with at most `n - 1` directed `Transfer<P>` values for `n` non-zero parties (not always the fewest possible), over any `P: Ord + Clone` key type.

## Installation

```toml
[dependencies]
fair-split = "0.2"

# Optional serde support:
# fair-split = { version = "0.2", features = ["serde"] }
```

## Examples

### Scaled Arithmetic and Rescaling

```rust
use fair_split::{Scale, Scaled, mul_ratio, rescale, round_half_even};

fn main() -> fair_split::Result<()> {
    // Half-even (banker's) rounding
    assert_eq!(round_half_even(25, 10)?, 2);
    assert_eq!(round_half_even(35, 10)?, 4);

    // Compile-time scale (10^4)
    let quantity = Scaled::<10_000>::from_whole(100)?;
    let centi: Scaled<100> = quantity.rescale()?;
    assert_eq!(centi.value(), 10_000);

    // Runtime Scale rescaling and ratio multiplication
    assert_eq!(rescale(12_350, Scale::TEN_THOUSAND, Scale::CENTI)?, 124);
    assert_eq!(mul_ratio(1_000_000, 175_000_000_000, Scale::E10)?, 17_500_000);
    Ok(())
}
```

### Applying a Rate (Parts per Ten Thousand)

```rust
use fair_split::{Rate, apply_rate};

fn main() -> fair_split::Result<()> {
    // 150 parts per 10_000 = 1.5%
    let rate = Rate::new(150)?;
    assert_eq!(rate.apply(1_000_000)?, 15_000);
    assert_eq!(apply_rate(3, 5_000)?, 2); // 1.5 -> 2 (even)
    Ok(())
}
```

### Basis Points and Parts per Million

```rust
use fair_split::{Bps, Ppm, check_sum_to_whole};

fn main() -> fair_split::Result<()> {
    let bps = Bps::new(5_000)?;
    assert_eq!(bps.apply_floor(3)?, 1);
    assert_eq!(bps.apply_half_even(3)?, 2);

    let weights = [Bps::new(4_000)?, Bps::new(6_000)?];
    check_sum_to_whole(&weights)?;

    // Ppm supports finer precision and rates above 1.0x
    let ppm = Ppm::new(106_667);
    assert_eq!(ppm.apply_half_even(1_000_000)?, 106_667);
    assert_eq!(Ppm::new(2_000_000).apply_floor(500)?, 1_000);
    Ok(())
}
```

### Largest-Remainder Allocation

```rust
use fair_split::{ResiduePolicy, allocate};

fn main() -> fair_split::Result<()> {
    let parts = allocate(100, &[1, 1, 1], ResiduePolicy::LargestWeight)?;
    assert_eq!(parts, vec![34, 33, 33]);

    let chosen = allocate(100, &[1, 1, 1], ResiduePolicy::Index(2))?;
    assert_eq!(chosen, vec![33, 33, 34]);

    let ranked = allocate(100, &[1, 1, 1], ResiduePolicy::Ranked(&[30, 10, 20]))?;
    assert_eq!(ranked, vec![33, 34, 33]);
    Ok(())
}
```

### Half-Even Allocation with One Residue Share

```rust
use fair_split::{ResiduePolicy, ResidueTarget, allocate, allocate_half_even};

fn main() -> fair_split::Result<()> {
    // Each share rounds 5 / 3 to 2; the residue (-1) goes entirely to index 0.
    assert_eq!(allocate_half_even(5, &[1, 1, 1], ResidueTarget::Index(0))?, vec![1, 2, 2]);
    // Largest remainder spreads the units instead.
    assert_eq!(allocate(5, &[1, 1, 1], ResiduePolicy::Index(0))?, vec![2, 2, 1]);
    Ok(())
}
```

### Cumulative Proportional Release

```rust
use fair_split::proportional_release;

fn main() -> fair_split::Result<()> {
    assert_eq!(proportional_release(1600, 11600, &[5800, 5800])?, vec![800, 800]);
    assert_eq!(proportional_release(1600, 11600, &[1, 11599])?, vec![0, 1600]);
    assert_eq!(proportional_release(10, 4, &[1, 1])?, vec![2, 3]);
    Ok(())
}
```

### Constant Amount That Clears a Growing Balance

```rust
use fair_split::{Scale, smallest_clearing_amount};

fn main() -> fair_split::Result<()> {
    // Grows by 1 % per step, then loses 340: 1000 -> 670 -> 337 -> 0.
    assert_eq!(smallest_clearing_amount(1_000, 1, Scale::CENTI, 3)?, 340);
    Ok(())
}
```

### Conservation Check and Pairwise Netting

```rust
use fair_split::{check_zero_sum, netting};

fn main() -> fair_split::Result<()> {
    let balances = [("alice", 30), ("bob", -10), ("carol", -20)];
    check_zero_sum(balances.iter().map(|(_, b)| b))?;

    let transfers = netting::settle(balances)?;
    assert_eq!(
        transfers,
        vec![
            netting::Transfer { from: "carol", to: "alice", value: 20 },
            netting::Transfer { from: "bob", to: "alice", value: 10 },
        ]
    );
    Ok(())
}
```

## Documentation

See [docs/00_overview.md](docs/00_overview.md) for the mathematical specification, precision guarantees, and module architecture.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT License](LICENSE-MIT) at your option.
