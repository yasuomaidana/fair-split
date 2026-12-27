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
    /// Divisor, total weight or number of steps was zero.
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
    /// A caller-supplied slice did not match the expected length.
    LengthMismatch {
        /// Expected slice length.
        expected: usize,
        /// Actual slice length.
        actual: usize,
    },
    /// Base amount for proportional release must be strictly positive.
    InvalidBase {
        /// The rejected base amount.
        base: i64,
    },
    /// Proportional release increment or per-step growth ratio must be non-negative.
    InvalidIncrement {
        /// The rejected increment or ratio.
        increment: i64,
    },
    /// Sum of proportional release increments exceeded the base amount.
    IncrementsExceedBase {
        /// Accumulated sum of increments.
        sum: i128,
        /// The base amount.
        base: i64,
    },
}

impl Error {
    /// Formats the rate and basis-point variants.
    fn fmt_rate(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRate { value } => {
                write!(f, "rate must be within 0..=1_000_000, got {value}")
            }
            Self::InvalidBps { value } => {
                write!(f, "basis points must be within 0..=10_000, got {value}")
            }
            Self::SumNotWhole { sum } => {
                write!(f, "basis points must sum to 10_000, got {sum}")
            }
            _ => unreachable!("fmt_rate is only called for rate variants"),
        }
    }
    /// Formats the allocation and release variants (kept apart to bound `fmt`'s complexity).
    fn fmt_release(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBase { base } => {
                write!(f, "base must be strictly positive, got {base}")
            }
            Self::InvalidIncrement { increment } => {
                write!(f, "increment must be non-negative, got {increment}")
            }
            Self::IncrementsExceedBase { sum, base } => {
                write!(f, "increments sum {sum} exceeds base {base}")
            }
            _ => unreachable!("fmt_release is only called for release variants"),
        }
    }

    /// Formats the sequence-shape and conservation variants.
    fn fmt_shape(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IndexOutOfBounds { index, len } => {
                write!(f, "index {index} out of bounds for length {len}")
            }
            Self::NonZeroSum { sum } => {
                write!(f, "conservation check failed: expected sum 0, got {sum}")
            }
            Self::LengthMismatch { expected, actual } => {
                write!(f, "length mismatch: expected {expected}, got {actual}")
            }
            _ => unreachable!("fmt_shape is only called for shape variants"),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Overflow => write!(f, "arithmetic overflow"),
            Self::DivisionByZero => write!(f, "division by zero"),
            Self::InvalidScale { scale } => {
                write!(f, "scale must be strictly positive, got {scale}")
            }
            Self::InvalidRate { .. } | Self::InvalidBps { .. } | Self::SumNotWhole { .. } => {
                self.fmt_rate(f)
            }
            Self::InvalidWeight { weight } => {
                write!(f, "allocation weight must be non-negative, got {weight}")
            }
            Self::EmptyInput => write!(f, "input sequence must not be empty"),
            Self::IndexOutOfBounds { .. }
            | Self::NonZeroSum { .. }
            | Self::LengthMismatch { .. } => self.fmt_shape(f),
            Self::InvalidBase { .. }
            | Self::InvalidIncrement { .. }
            | Self::IncrementsExceedBase { .. } => self.fmt_release(f),
        }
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
    #[case(Error::LengthMismatch { expected: 3, actual: 2 }, "length mismatch: expected 3, got 2")]
    #[case(Error::InvalidBase { base: 0 }, "base must be strictly positive, got 0")]
    #[case(
        Error::InvalidIncrement { increment: -3 },
        "increment must be non-negative, got -3"
    )]
    #[case(
        Error::IncrementsExceedBase { sum: 11, base: 10 },
        "increments sum 11 exceeds base 10"
    )]
    fn formats_all_error_variants(#[case] err: Error, #[case] expected: &str) {
        assert_eq!(err.to_string(), expected);
    }
}
