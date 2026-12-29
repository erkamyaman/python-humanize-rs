//! Python's humanize for Rust. See the README.

#![forbid(unsafe_code)]

mod catalogs;
mod datetime;
mod error;
mod exact;
mod filesize;
mod i18n;
mod lists;
mod locale_alias;
mod number;
mod printable;
mod pyfmt;
#[doc(hidden)]
pub mod text;
mod time;

pub use datetime::{Date, DateTime, TimeDelta};
pub use error::Error;
pub use filesize::{NaturalSizeOptions, naturalsize};
pub use i18n::{LOCALES, Locale};
pub use lists::natural_list;
pub use number::{
    ClampOptions, Gender, IntWordOptions, MetricOptions, Number, OrdinalOptions, ParseNumberError,
    ScientificOptions, apnumber, clamp, fractional, intcomma, intword, metric, ordinal, scientific,
};
pub use time::{
    Day, NaturalDateOptions, NaturalDayOptions, NaturalDeltaOptions, NaturalTimeOptions,
    PreciseDeltaOptions, TimeValue, Unit, naturaldate, naturalday, naturaldelta, naturaltime,
    precisedelta,
};
