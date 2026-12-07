//! Non-negative rates expressed in parts per ten thousand (`10_000` = 1.0).

use crate::{Error, Result, round_half_even};

/// Scale denominator for rates in parts per ten thousand (`1` unit = `0.0001`).
pub const RATE_SCALE: i32 = 10_000;

/// Maximum accepted rate: `1_000_000` parts per ten thousand (`100.0x`).
pub const MAX_RATE: i32 = 1_000_000;

/// Scale denominator for basis points (`10_000` = `100%`).
pub const BPS_SCALE: u32 = 10_000;

/// Scale denominator for parts per million (`1_000_000` = `100%`).
pub const PPM_SCALE: u32 = 1_000_000;

/// A validated non-negative rate expressed in parts per ten thousand.
///
/// For example, `150` represents `0.015` (`1.5%`), and `10_000` represents `1.0` (`100%`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "i32", into = "i32"))]
pub struct Rate(i32);

impl Rate {
    /// Zero rate (`0 / 10_000`).
    pub const ZERO: Self = Self(0);

    /// Unit rate (`10_000 / 10_000 = 1.0`).
    pub const ONE: Self = Self(RATE_SCALE);

    /// Constructs a [`Rate`] from parts per ten thousand.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidRate`] if `value` is outside `0..=MAX_RATE`.
    pub const fn new(value: i32) -> Result<Self> {
        if value < 0 || value > MAX_RATE {
            return Err(Error::InvalidRate { value });
        }
        Ok(Self(value))
    }

    /// Returns the raw integer value in parts per ten thousand.
    #[must_use]
    pub const fn get(self) -> i32 {
        self.0
    }

    /// Multiplies `value` by this rate using an `i128` intermediate and half-even rounding.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Overflow`] if the rounded product exceeds `i64`.
    pub fn apply(self, value: i64) -> Result<i64> {
        let product = (value as i128)
            .checked_mul(self.0 as i128)
            .ok_or(Error::Overflow)?;
        round_half_even(product, RATE_SCALE as i128)
    }
}

impl TryFrom<i32> for Rate {
    type Error = Error;

    fn try_from(value: i32) -> Result<Self> {
        Self::new(value)
    }
}

impl From<Rate> for i32 {
    fn from(rate: Rate) -> Self {
        rate.0
    }
}

/// Applies a rate expressed in parts per ten thousand to `value` with half-even rounding.
///
/// # Errors
///
/// - [`Error::InvalidRate`] if `rate` is outside `0..=MAX_RATE`.
/// - [`Error::Overflow`] if the rounded result exceeds `i64`.
pub fn apply_rate(value: i64, rate: i32) -> Result<i64> {
    Rate::new(rate)?.apply(value)
}

fn apply_scaled_floor(amount: i64, numerator: u32, denominator: u32) -> Result<i64> {
    let product = i128::from(amount) * i128::from(numerator);
    let floored = product.div_euclid(i128::from(denominator));
    i64::try_from(floored).map_err(|_| Error::Overflow)
}

fn apply_scaled_half_even(amount: i64, numerator: u32, denominator: u32) -> Result<i64> {
    round_half_even(
        i128::from(amount) * i128::from(numerator),
        i128::from(denominator),
    )
}

/// A validated rate in basis points (`0..=10_000`, where `10_000` equals `100%`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "u32", into = "u32"))]
pub struct Bps(u32);

impl Bps {
    /// Zero basis points (`0 / 10_000`).
    pub const ZERO: Self = Self(0);

    /// Whole rate (`10_000 / 10_000 = 100%`).
    pub const WHOLE: Self = Self(BPS_SCALE);

    /// Constructs a [`Bps`] value after verifying it lies within `0..=10_000`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidBps`] if `value > BPS_SCALE`.
    pub const fn new(value: u32) -> Result<Self> {
        if value > BPS_SCALE {
            return Err(Error::InvalidBps { value });
        }
        Ok(Self(value))
    }

    /// Returns the raw integer value in basis points.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }

    /// Applies this basis-points rate to `amount` using floor division in `i128`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Overflow`] if the floored result exceeds `i64`.
    pub fn apply_floor(self, amount: i64) -> Result<i64> {
        apply_scaled_floor(amount, self.0, BPS_SCALE)
    }

    /// Applies this basis-points rate to `amount` using half-even rounding in `i128`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Overflow`] if the rounded result exceeds `i64`.
    pub fn apply_half_even(self, amount: i64) -> Result<i64> {
        apply_scaled_half_even(amount, self.0, BPS_SCALE)
    }
}

impl TryFrom<u32> for Bps {
    type Error = Error;

    fn try_from(value: u32) -> Result<Self> {
        Self::new(value)
    }
}

impl From<Bps> for u32 {
    fn from(bps: Bps) -> Self {
        bps.0
    }
}

/// A non-negative rate expressed in parts per million (`1_000_000` = `100%`).
///
/// Unlike [`Bps`], values above `1_000_000` (such as `2_000_000` for `2.0x`) are permitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct Ppm(u32);

impl Ppm {
    /// Zero parts per million (`0 / 1_000_000`).
    pub const ZERO: Self = Self(0);

    /// Whole rate (`1_000_000 / 1_000_000 = 100%`).
    pub const WHOLE: Self = Self(PPM_SCALE);

    /// Constructs a [`Ppm`] value from parts per million.
    #[must_use]
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    /// Returns the raw integer value in parts per million.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }

    /// Applies this parts-per-million rate to `amount` using floor division in `i128`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Overflow`] if the floored result exceeds `i64`.
    pub fn apply_floor(self, amount: i64) -> Result<i64> {
        apply_scaled_floor(amount, self.0, PPM_SCALE)
    }

    /// Applies this parts-per-million rate to `amount` using half-even rounding in `i128`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Overflow`] if the rounded result exceeds `i64`.
    pub fn apply_half_even(self, amount: i64) -> Result<i64> {
        apply_scaled_half_even(amount, self.0, PPM_SCALE)
    }
}

impl From<u32> for Ppm {
    fn from(value: u32) -> Self {
        Self::new(value)
    }
}

impl From<Ppm> for u32 {
    fn from(ppm: Ppm) -> Self {
        ppm.0
    }
}

/// Verifies that a slice of [`Bps`] values sums to [`BPS_SCALE`] (`10_000`).
///
/// # Errors
///
/// Returns [`Error::SumNotWhole`] containing the actual sum if `values` does not sum to `10_000`.
pub fn check_sum_to_whole(values: &[Bps]) -> Result<()> {
    let sum: u128 = values.iter().map(|b| u128::from(b.get())).sum();
    if sum == u128::from(BPS_SCALE) {
        Ok(())
    } else {
        Err(Error::SumNotWhole { sum })
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case(-1)]
    #[case(MAX_RATE + 1)]
    fn rejects_out_of_range_rate(#[case] raw: i32) {
        assert_eq!(Rate::try_from(raw), Err(Error::InvalidRate { value: raw }));
    }

    #[rstest]
    #[case(1_000_000, 150, 15_000)]
    #[case(1, 5_000, 0)]
    #[case(3, 5_000, 2)]
    #[case(-3, 5_000, -2)]
    #[case(500, 0, 0)]
    #[case(500, RATE_SCALE, 500)]
    fn applies_rate_with_half_even_rounding(
        #[case] value: i64,
        #[case] rate: i32,
        #[case] expected: i64,
    ) {
        assert_eq!(apply_rate(value, rate), Ok(expected));
    }

    #[test]
    fn apply_reports_overflow() {
        let rate = Rate::try_from(MAX_RATE);
        assert_eq!(rate.map(Rate::get), Ok(MAX_RATE));
        assert_eq!(rate.map(i32::from), Ok(MAX_RATE));
        assert_eq!(apply_rate(i64::MAX, MAX_RATE), Err(Error::Overflow));
    }

    #[rstest]
    #[case(0)]
    #[case(BPS_SCALE)]
    fn bps_accepts_valid_values(#[case] raw: u32) {
        assert_eq!(Bps::new(raw).map(Bps::get), Ok(raw));
        assert_eq!(Bps::try_from(raw).map(u32::from), Ok(raw));
    }

    #[test]
    fn bps_rejects_above_whole_and_exposes_constants() {
        assert_eq!(Bps::ZERO.get(), 0);
        assert_eq!(Bps::WHOLE.get(), BPS_SCALE);
        assert_eq!(
            Bps::new(BPS_SCALE + 1),
            Err(Error::InvalidBps { value: 10_001 })
        );
        assert_eq!(
            Bps::try_from(BPS_SCALE + 1),
            Err(Error::InvalidBps { value: 10_001 })
        );
    }

    #[rstest]
    #[case(0)]
    #[case(106_667)]
    #[case(PPM_SCALE)]
    #[case(2_000_000)]
    #[case(u32::MAX)]
    fn ppm_constructs_and_converts(#[case] raw: u32) {
        assert_eq!(Ppm::new(raw).get(), raw);
        assert_eq!(u32::from(Ppm::from(raw)), raw);
        assert_eq!(Ppm::ZERO.get(), 0);
        assert_eq!(Ppm::WHOLE.get(), PPM_SCALE);
    }

    #[rstest]
    #[case(0, 500, 0, 0)]
    #[case(BPS_SCALE, 500, 500, 500)]
    #[case(5_000, 1, 0, 0)]
    #[case(5_000, 2, 1, 1)]
    #[case(5_000, 3, 1, 2)]
    #[case(5_000, -3, -2, -2)]
    fn bps_applies_floor_and_half_even(
        #[case] raw_bps: u32,
        #[case] amount: i64,
        #[case] expected_floor: i64,
        #[case] expected_half_even: i64,
    ) {
        let bps = Bps::new(raw_bps);
        assert_eq!(bps.and_then(|b| b.apply_floor(amount)), Ok(expected_floor));
        assert_eq!(
            bps.and_then(|b| b.apply_half_even(amount)),
            Ok(expected_half_even)
        );
    }

    #[rstest]
    #[case(0, 500, 0, 0)]
    #[case(PPM_SCALE, 500, 500, 500)]
    #[case(500_000, 1, 0, 0)]
    #[case(500_000, 2, 1, 1)]
    #[case(500_000, 3, 1, 2)]
    #[case(500_000, -3, -2, -2)]
    #[case(106_667, 1_000_000, 106_667, 106_667)]
    #[case(2_000_000, 500, 1_000, 1_000)]
    fn ppm_applies_floor_and_half_even(
        #[case] raw_ppm: u32,
        #[case] amount: i64,
        #[case] expected_floor: i64,
        #[case] expected_half_even: i64,
    ) {
        let ppm = Ppm::new(raw_ppm);
        assert_eq!(ppm.apply_floor(amount), Ok(expected_floor));
        assert_eq!(ppm.apply_half_even(amount), Ok(expected_half_even));
    }

    #[rstest]
    #[case(i64::MAX)]
    #[case(i64::MIN)]
    fn ppm_reports_overflow(#[case] amount: i64) {
        let ppm = Ppm::new(2_000_000);
        assert_eq!(ppm.apply_floor(amount), Err(Error::Overflow));
        assert_eq!(ppm.apply_half_even(amount), Err(Error::Overflow));
    }

    #[rstest]
    #[case(&[], Err(Error::SumNotWhole { sum: 0 }))]
    #[case(&[4_000, 5_999], Err(Error::SumNotWhole { sum: 9_999 }))]
    #[case(&[4_000, 6_000], Ok(()))]
    #[case(&[4_000, 6_001], Err(Error::SumNotWhole { sum: 10_001 }))]
    fn check_sum_to_whole_validates_sum(#[case] raw: &[u32], #[case] expected: Result<()>) {
        let bps: Vec<Bps> = raw.iter().filter_map(|&v| Bps::new(v).ok()).collect();
        assert_eq!(bps.len(), raw.len());
        assert_eq!(check_sum_to_whole(&bps), expected);
    }
}
