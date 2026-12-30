use std::fmt;

use crate::Unit;
use crate::text::str_repr;

/// What humanize raises for an argument it cannot use. `Display` gives humanize's message.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// No translation catalog for this locale name (Python raises `FileNotFoundError`).
    LocaleNotFound(String),
    /// A format or a precision Python cannot apply: `exception` is the class Python raises
    /// (mostly `TypeError` or `ValueError`), `message` its text.
    InvalidFormat {
        exception: &'static str,
        message: String,
    },
    /// A unit name that is not a [`Unit`] (Python raises `KeyError`), upper-cased as humanize
    /// looks it up.
    UnknownUnit(String),
    /// A `minimum_unit` above seconds given to `naturaldelta` or `naturaltime` (`ValueError`).
    UnsupportedMinimumUnit(Unit),
    /// `precisedelta`'s `minimum_unit` suppressed along with every unit above it (`ValueError`).
    MinimumUnitSuppressed,
    /// A date, datetime or timedelta outside Python's range, or a number too large for a float
    /// (`OverflowError`), with Python's message.
    Overflow(String),
    /// A value Python's `datetime` rejects (`ValueError`), with Python's message: a NaN number of
    /// seconds, a day that does not exist, a string `fromisoformat` cannot read.
    InvalidValue(String),
    /// A NaN where humanize needs a whole number (Python raises `ValueError`).
    NanToInteger,
    /// A timedelta divided by zero (Python raises `ZeroDivisionError`).
    DivisionByZero,
}

impl Error {
    /// The class of the exception Python raises for this error.
    pub fn python_exception(&self) -> &'static str {
        match self {
            Error::LocaleNotFound(_) => "FileNotFoundError",
            Error::InvalidFormat { exception, .. } => exception,
            Error::UnknownUnit(_) => "KeyError",
            Error::UnsupportedMinimumUnit(_)
            | Error::MinimumUnitSuppressed
            | Error::InvalidValue(_)
            | Error::NanToInteger => "ValueError",
            Error::Overflow(_) => "OverflowError",
            Error::DivisionByZero => "ZeroDivisionError",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::LocaleNotFound(_) => {
                f.write_str("[Errno 2] No translation file found for domain: 'humanize'")
            }
            Error::InvalidFormat { message, .. } => f.write_str(message),
            Error::UnknownUnit(name) => f.write_str(&str_repr(name)),
            Error::UnsupportedMinimumUnit(unit) => {
                write!(f, "Minimum unit '{unit}' not supported")
            }
            Error::MinimumUnitSuppressed => {
                f.write_str("Minimum unit is suppressed and no suitable replacement was found")
            }
            Error::Overflow(message) | Error::InvalidValue(message) => f.write_str(message),
            Error::NanToInteger => f.write_str("cannot convert float NaN to integer"),
            Error::DivisionByZero => f.write_str("integer division or modulo by zero"),
        }
    }
}

impl std::error::Error for Error {}
