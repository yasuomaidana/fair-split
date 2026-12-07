//! Error types for checked scaled-integer arithmetic, allocation, and netting.

use core::fmt;

/// Convenience result alias using [`enum@Error`].
pub type Result<T> = core::result::Result<T, Error>;

/// Errors returned by checked arithmetic, allocation, conservation, and netting operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Error {
    /// Intermediate or final value exceeded the representable `i64` or `i128` range.
    Overflow,
    /// Divisor or total weight was zero.
    DivisionByZero,
    /// Scale factor must be strictly positive.
    InvalidScale {
        /// The rejected scale factor.
        scale: i64,
    },
    /// Rate in parts per ten thousand fell outside `0..=MAX_RATE`.
    InvalidRate {
        /// The rejected rate value.
        value: i32,
    },
    /// Basis points fell outside `0..=10_000`.
    InvalidBps {
        /// The rejected basis-points value.
        value: u32,
    },
    /// Basis-points slice did not sum to `10_000`.
    SumNotWhole {
        /// Actual accumulated sum of the basis-points values.
        sum: u128,
    },
    /// An allocation weight was negative.
    InvalidWeight {
        /// The rejected weight value.
        weight: i64,
    },
    /// An operation required at least one input item.
    EmptyInput,
    /// A residue target index exceeded the number of parts.
    IndexOutOfBounds {
        /// Requested target index.
        index: usize,
        /// Number of available parts.
        len: usize,
    },
    /// Signed values failed the zero-sum conservation check.
    NonZeroSum {
        /// Actual accumulated sum of the signed values.
        sum: i128,
    },
}

impl Error {
    fn as_static_str(self) -> Option<&'static str> {
        match self {
            Self::Overflow => Some("arithmetic overflow"),
            Self::DivisionByZero => Some("division by zero"),
            Self::EmptyInput => Some("input sequence must not be empty"),
            _ => None,
        }
    }

    fn fmt_rate_or_scale(self, f: &mut fmt::Formatter<'_>) -> Option<fmt::Result> {
        match self {
            Self::InvalidScale { scale } => {
                Some(write!(f, "scale must be strictly positive, got {scale}"))
            }
            Self::InvalidRate { value } => {
                Some(write!(f, "rate must be within 0..=1_000_000, got {value}"))
            }
            Self::InvalidBps { value } => Some(write!(
                f,
                "basis points must be within 0..=10_000, got {value}"
            )),
            Self::SumNotWhole { sum } => {
                Some(write!(f, "basis points must sum to 10_000, got {sum}"))
            }
            _ => None,
        }
    }

    fn fmt_alloc_or_conserve(self, f: &mut fmt::Formatter<'_>) -> Option<fmt::Result> {
        match self {
            Self::InvalidWeight { weight } => Some(write!(
                f,
                "allocation weight must be non-negative, got {weight}"
            )),
            Self::IndexOutOfBounds { index, len } => {
                Some(write!(f, "index {index} out of bounds for length {len}"))
            }
            Self::NonZeroSum { sum } => Some(write!(
                f,
                "conservation check failed: expected sum 0, got {sum}"
            )),
            _ => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(msg) = self.as_static_str() {
            return f.write_str(msg);
        }
        if let Some(res) = self.fmt_rate_or_scale(f) {
            return res;
        }
        self.fmt_alloc_or_conserve(f).unwrap_or(Ok(()))
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case(Error::Overflow, "arithmetic overflow")]
    #[case(Error::DivisionByZero, "division by zero")]
    #[case(Error::InvalidScale { scale: 0 }, "scale must be strictly positive, got 0")]
    #[case(Error::InvalidRate { value: -1 }, "rate must be within 0..=1_000_000, got -1")]
    #[case(Error::InvalidBps { value: 10_001 }, "basis points must be within 0..=10_000, got 10001")]
    #[case(Error::SumNotWhole { sum: 9_999 }, "basis points must sum to 10_000, got 9999")]
    #[case(Error::InvalidWeight { weight: -2 }, "allocation weight must be non-negative, got -2")]
    #[case(Error::EmptyInput, "input sequence must not be empty")]
    #[case(Error::IndexOutOfBounds { index: 3, len: 2 }, "index 3 out of bounds for length 2")]
    #[case(Error::NonZeroSum { sum: 7 }, "conservation check failed: expected sum 0, got 7")]
    fn formats_all_error_variants(#[case] err: Error, #[case] expected: &str) {
        assert_eq!(err.to_string(), expected);
    }
}
