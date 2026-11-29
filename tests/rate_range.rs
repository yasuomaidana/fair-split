//! Pins the accepted range of [`Rate`] and the behaviour of [`apply_rate`] at and above
//! `10_000` parts per ten thousand (`1.0`).
//!
//! Callers apply rates above `1.0`. A bounded rate type added later must sit beside
//! [`Rate`]; these tests fail if the existing range or results are narrowed.

use fair_split::{Error, MAX_RATE, RATE_SCALE, Rate, apply_rate};
use rstest::rstest;

#[test]
fn rate_bounds_are_pinned() {
    assert_eq!(RATE_SCALE, 10_000);
    assert_eq!(MAX_RATE, 1_000_000);
    assert_eq!(Rate::new(MAX_RATE).map(Rate::get), Ok(1_000_000));
    assert_eq!(
        Rate::new(MAX_RATE + 1),
        Err(Error::InvalidRate { value: 1_000_001 })
    );
}

#[rstest]
#[case(10_000)]
#[case(10_001)]
#[case(25_000)]
#[case(500_000)]
#[case(999_999)]
#[case(1_000_000)]
fn rates_from_one_to_max_are_accepted(#[case] raw: i32) {
    assert_eq!(Rate::new(raw).map(Rate::get), Ok(raw));
    assert_eq!(Rate::try_from(raw).map(i32::from), Ok(raw));
}

#[rstest]
#[case(12_345, 10_000, 12_345)]
#[case(12_345, 10_001, 12_346)]
#[case(10_000, 10_001, 10_001)]
#[case(5_000, 10_001, 5_000)]
#[case(15_000, 10_001, 15_002)]
#[case(-15_000, 10_001, -15_002)]
#[case(1_000, 25_000, 2_500)]
#[case(3, 15_000, 4)]
#[case(5, 15_000, 8)]
#[case(1_000_000, 1_000_000, 100_000_000)]
#[case(-7, 1_000_000, -700)]
fn apply_rate_at_and_above_one(#[case] value: i64, #[case] rate: i32, #[case] expected: i64) {
    assert_eq!(apply_rate(value, rate), Ok(expected));
    assert_eq!(Rate::new(rate).and_then(|r| r.apply(value)), Ok(expected));
}

#[test]
fn apply_rate_above_max_is_rejected() {
    assert_eq!(
        apply_rate(1, MAX_RATE + 1),
        Err(Error::InvalidRate { value: 1_000_001 })
    );
}
