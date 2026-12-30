//! Python's `datetime.timedelta`, `datetime.date` and `datetime.datetime`, with the arithmetic,
//! range errors and `strftime` humanize relies on. A naive datetime counts as UTC, except where
//! a function takes the offset of the local clock.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::str::FromStr;

use crate::Error;

const US_PER_SEC: i128 = 1_000_000;
const US_PER_DAY: i128 = 86_400 * US_PER_SEC;
const MAX_DAYS: i64 = 999_999_999;
const UNIX_EPOCH_ORDINAL: i64 = 719_163;

const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// A duration, as Python's `datetime.timedelta`: whole days, seconds (0 to 86399) and
/// microseconds (0 to 999999), always normalized so only `days` is negative, within plus or minus
/// 999,999,999 days.
///
/// ```
/// use python_humanize_rs::TimeDelta;
/// let d = TimeDelta::new(0, -1, 0).unwrap();
/// assert_eq!((d.days(), d.seconds(), d.microseconds()), (-1, 86399, 0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TimeDelta {
    days: i64,
    seconds: i64,
    microseconds: i64,
}

impl TimeDelta {
    /// No time at all.
    pub const ZERO: TimeDelta = TimeDelta {
        days: 0,
        seconds: 0,
        microseconds: 0,
    };

    /// `timedelta(days=days, seconds=seconds, microseconds=microseconds)`, normalized. Fails as
    /// Python does (`OverflowError`) past 999,999,999 days.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// assert_eq!(TimeDelta::new(1, 90_000, 0).unwrap().days(), 2);
    /// assert!(TimeDelta::new(1_000_000_000, 0, 0).is_err());
    /// ```
    pub fn new(days: i64, seconds: i64, microseconds: i64) -> Result<TimeDelta, Error> {
        let us = i128::from(days) * US_PER_DAY
            + i128::from(seconds) * US_PER_SEC
            + i128::from(microseconds);
        TimeDelta::from_micros(us)
    }

    /// `timedelta(seconds=seconds)` for a whole number of seconds.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// assert_eq!(TimeDelta::from_secs(-1).unwrap().seconds(), 86399);
    /// ```
    pub fn from_secs(seconds: i64) -> Result<TimeDelta, Error> {
        TimeDelta::from_micros(i128::from(seconds) * US_PER_SEC)
    }

    /// `timedelta(days=days)`.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// assert_eq!(TimeDelta::from_days(2).unwrap().days(), 2);
    /// assert!(TimeDelta::from_days(1_000_000_000).is_err());
    /// ```
    pub fn from_days(days: i64) -> Result<TimeDelta, Error> {
        TimeDelta::new(days, 0, 0)
    }

    /// `timedelta(weeks=weeks)`.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// assert_eq!(TimeDelta::from_weeks(1).unwrap().days(), 7);
    /// ```
    pub fn from_weeks(weeks: i64) -> Result<TimeDelta, Error> {
        let days = weeks.checked_mul(7).ok_or_else(c_int_overflow)?;

        TimeDelta::new(days, 0, 0)
    }

    /// `timedelta(hours=hours)`.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// assert_eq!(TimeDelta::from_hours(1).unwrap().seconds(), 3600);
    /// ```
    pub fn from_hours(hours: i64) -> Result<TimeDelta, Error> {
        let secs = hours.checked_mul(3600).ok_or_else(c_int_overflow)?;

        TimeDelta::from_secs(secs)
    }

    /// `timedelta(minutes=minutes)`.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// assert_eq!(TimeDelta::from_minutes(90).unwrap().seconds(), 5400);
    /// ```
    pub fn from_minutes(minutes: i64) -> Result<TimeDelta, Error> {
        let secs = minutes.checked_mul(60).ok_or_else(c_int_overflow)?;

        TimeDelta::from_secs(secs)
    }

    /// `timedelta(milliseconds=millis)`.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// assert_eq!(TimeDelta::from_millis(1500).unwrap().microseconds(), 500_000);
    /// ```
    pub fn from_millis(millis: i64) -> Result<TimeDelta, Error> {
        TimeDelta::from_micros(i128::from(millis) * 1000)
    }

    /// `timedelta(seconds=seconds)` for a float: rounded half-even to whole microseconds, as
    /// Python does. NaN fails with `ValueError`, infinities and values past the range with
    /// `OverflowError`, with Python's messages.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// assert_eq!(TimeDelta::from_secs_f64(2.5e-6).unwrap().microseconds(), 2);
    /// assert_eq!(TimeDelta::from_secs_f64(1.5e-6).unwrap().microseconds(), 2);
    /// assert!(TimeDelta::from_secs_f64(f64::NAN).is_err());
    /// ```
    pub fn from_secs_f64(seconds: f64) -> Result<TimeDelta, Error> {
        if seconds.is_nan() {
            return Err(Error::InvalidValue(
                "cannot convert float NaN to integer".into(),
            ));
        }
        if seconds.is_infinite() {
            return Err(Error::Overflow(
                "cannot convert float infinity to integer".into(),
            ));
        }
        let whole = seconds.trunc();
        if whole.abs() >= 1e30 {
            return Err(c_int_overflow());
        }
        let mut us = whole as i128 * US_PER_SEC;
        let frac_us = (seconds - whole) * 1e6;
        let frac_whole = frac_us.trunc();
        us += frac_whole as i128;
        let leftover = frac_us - frac_whole;
        if leftover != 0.0 {
            let mut rounded = leftover.round();
            if (rounded - leftover).abs() == 0.5 {
                // CPython rounds the leftover half to even on the whole microsecond total.
                let odd = (us & 1) as f64;
                rounded = 2.0 * ((leftover + odd) * 0.5).round() - odd;
            }
            us += rounded as i128;
        }
        TimeDelta::from_micros(us)
    }

    /// `timedelta(microseconds=us)`.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// assert_eq!(TimeDelta::from_micros(3).unwrap().microseconds(), 3);
    /// ```
    pub fn from_micros(us: i128) -> Result<TimeDelta, Error> {
        let days = us.div_euclid(US_PER_DAY);
        let rest = us.rem_euclid(US_PER_DAY);
        if days > i128::from(i32::MAX) || days < i128::from(i32::MIN) {
            return Err(c_int_overflow());
        }
        let days = days as i64;
        if days.abs() > MAX_DAYS {
            return Err(Error::Overflow(format!(
                "days={days}; must have magnitude <= {MAX_DAYS}"
            )));
        }
        Ok(TimeDelta {
            days,
            seconds: (rest / US_PER_SEC) as i64,
            microseconds: (rest % US_PER_SEC) as i64,
        })
    }

    pub(crate) fn total_micros(self) -> i128 {
        i128::from(self.days) * US_PER_DAY
            + i128::from(self.seconds) * US_PER_SEC
            + i128::from(self.microseconds)
    }

    /// Whole days, negative for a negative duration.
    pub fn days(self) -> i64 {
        self.days
    }

    /// Seconds past the whole days, 0 to 86399.
    pub fn seconds(self) -> i64 {
        self.seconds
    }

    /// Microseconds past the whole seconds, 0 to 999999.
    pub fn microseconds(self) -> i64 {
        self.microseconds
    }

    /// `timedelta.total_seconds()`: the whole duration as a float.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// assert_eq!(TimeDelta::new(1, 90, 0).unwrap().total_seconds(), 86490.0);
    /// ```
    pub fn total_seconds(self) -> f64 {
        let us = self.total_micros();
        if us.unsigned_abs() <= 1 << 53 {
            return us as f64 / 1e6;
        }

        format!("{us}e-6").parse().expect("a whole number")
    }

    /// `abs(delta)`: the same duration, never negative.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// assert_eq!(TimeDelta::from_secs(-5).unwrap().abs(), TimeDelta::from_secs(5).unwrap());
    /// ```
    pub fn abs(self) -> TimeDelta {
        let us = self.total_micros().abs();
        TimeDelta::from_micros(us).unwrap_or(self)
    }

    /// `timedelta + timedelta`. Fails past 999,999,999 days, as Python's OverflowError does.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// let d = TimeDelta::new(0, 7200, 0).unwrap();
    /// assert_eq!(TimeDelta::from_secs(90).unwrap().checked_add(d).unwrap().seconds(), 7290);
    /// ```
    pub fn checked_add(self, other: TimeDelta) -> Result<TimeDelta, Error> {
        TimeDelta::from_micros(self.total_micros() + other.total_micros())
    }

    /// `timedelta - timedelta`. Fails past 999,999,999 days, as Python's OverflowError does.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// let a = TimeDelta::new(1, 90, 0).unwrap();
    /// let b = TimeDelta::new(0, 7200, 0).unwrap();
    /// assert_eq!(a.checked_sub(b).unwrap().seconds(), 22 * 3600 + 90);
    /// ```
    pub fn checked_sub(self, other: TimeDelta) -> Result<TimeDelta, Error> {
        TimeDelta::from_micros(self.total_micros() - other.total_micros())
    }

    /// `timedelta * n` for a whole number. Fails past 999,999,999 days, as Python's
    /// OverflowError does.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// let d = TimeDelta::new(1, 90, 0).unwrap();
    /// assert_eq!(d.checked_mul(2).unwrap().days(), 2);
    /// ```
    pub fn checked_mul(self, n: i64) -> Result<TimeDelta, Error> {
        let us = self
            .total_micros()
            .checked_mul(i128::from(n))
            .ok_or_else(c_int_overflow)?;

        TimeDelta::from_micros(us)
    }

    /// `-timedelta`. Fails past 999,999,999 days, as Python's OverflowError does.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// let d = TimeDelta::new(1, 90, 0).unwrap();
    /// assert_eq!(d.checked_neg().unwrap().days(), -2);
    /// ```
    pub fn checked_neg(self) -> Result<TimeDelta, Error> {
        TimeDelta::from_micros(-self.total_micros())
    }

    /// `timedelta // n` for a whole number, rounded down to a whole microsecond. Fails with
    /// Python's ZeroDivisionError when `n` is zero, and OverflowError past 999,999,999 days.
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// let d = TimeDelta::new(1, 90, 0).unwrap();
    /// assert_eq!(d.checked_div(2).unwrap().seconds(), 12 * 3600 + 45);
    /// ```
    pub fn checked_div(self, n: i64) -> Result<TimeDelta, Error> {
        if n == 0 {
            return Err(Error::DivisionByZero);
        }

        let n = i128::from(n);
        let us = self.total_micros() * n.signum();

        TimeDelta::from_micros(us.div_euclid(n.abs()))
    }
}

impl fmt::Display for TimeDelta {
    /// `str(timedelta)`: `H:MM:SS` with days in front when there are any (`1 day, 0:01:30`).
    ///
    /// ```
    /// use python_humanize_rs::TimeDelta;
    /// assert_eq!(TimeDelta::new(1, 90, 0).unwrap().to_string(), "1 day, 0:01:30");
    /// assert_eq!(TimeDelta::from_secs(5).unwrap().to_string(), "0:00:05");
    /// ```
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mm = self.seconds / 60;
        let ss = self.seconds % 60;
        let hh = mm / 60;
        let mm = mm % 60;
        let mut clock = format!("{hh}:{mm:02}:{ss:02}");
        if self.microseconds != 0 {
            clock = format!("{clock}.{:06}", self.microseconds);
        }
        if self.days == 0 {
            return f.write_str(&clock);
        }
        let unit = if self.days.abs() == 1 { "day" } else { "days" };

        write!(f, "{} {unit}, {clock}", self.days)
    }
}

fn c_int_overflow() -> Error {
    Error::Overflow("Python int too large to convert to C int".into())
}

fn date_out_of_range() -> Error {
    Error::Overflow("date value out of range".into())
}

fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i64, month: u8) -> u8 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_before_year(year: i64) -> i64 {
    let y = year - 1;
    y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400)
}

fn days_before_month(year: i64, month: u8) -> i64 {
    (1..month).map(|m| i64::from(days_in_month(year, m))).sum()
}

fn week1_monday(year: i64) -> i64 {
    let first = days_before_year(year) + 1;
    let weekday = (first + 6).rem_euclid(7);
    let monday = first - weekday;
    if weekday > 3 { monday + 7 } else { monday }
}

/// A calendar date, as Python's `datetime.date`: years 1 to 9999.
///
/// ```
/// use python_humanize_rs::Date;
/// let d = Date::new(2023, 11, 14).unwrap();
/// assert_eq!(d.strftime("%a %b %d %Y"), "Tue Nov 14 2023");
/// assert_eq!(d.to_string(), "2023-11-14");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: i32,
    month: u8,
    day: u8,
}

impl Date {
    /// `date(year, month, day)`, failing with Python's `ValueError` messages for a day that does
    /// not exist.
    ///
    /// ```
    /// use python_humanize_rs::Date;
    /// assert_eq!(Date::new(2023, 2, 29).unwrap_err().to_string(), "day is out of range for month");
    /// ```
    pub fn new(year: i32, month: u32, day: u32) -> Result<Date, Error> {
        if !(1..=9999).contains(&year) {
            return Err(Error::InvalidValue(format!("year {year} is out of range")));
        }
        if !(1..=12).contains(&month) {
            return Err(Error::InvalidValue("month must be in 1..12".into()));
        }
        let month = month as u8;
        if day < 1 || day > u32::from(days_in_month(year.into(), month)) {
            return Err(Error::InvalidValue("day is out of range for month".into()));
        }
        Ok(Date {
            year,
            month,
            day: day as u8,
        })
    }

    /// The year, 1 to 9999.
    pub fn year(self) -> i32 {
        self.year
    }

    /// The month, 1 to 12.
    pub fn month(self) -> u32 {
        self.month.into()
    }

    /// The day of the month, from 1.
    pub fn day(self) -> u32 {
        self.day.into()
    }

    /// `date.weekday()`: Monday is 0, Sunday 6.
    ///
    /// ```
    /// use python_humanize_rs::Date;
    /// assert_eq!(Date::new(2023, 11, 14).unwrap().weekday(), 1);
    /// ```
    pub fn weekday(self) -> u32 {
        ((self.ordinal() + 6) % 7) as u32
    }

    /// `date.isoweekday()`: Monday is 1, Sunday 7.
    ///
    /// ```
    /// use python_humanize_rs::Date;
    /// assert_eq!(Date::new(2023, 11, 14).unwrap().isoweekday(), 2);
    /// ```
    pub fn isoweekday(self) -> u32 {
        self.weekday() + 1
    }

    /// `date.toordinal()`: 1 for January 1 of year 1.
    ///
    /// ```
    /// use python_humanize_rs::Date;
    /// assert_eq!(Date::new(2023, 11, 14).unwrap().to_ordinal(), 738838);
    /// ```
    pub fn to_ordinal(self) -> i64 {
        self.ordinal()
    }

    /// `date.fromordinal(n)`, failing as Python does for a day before year 1 or after year 9999.
    ///
    /// ```
    /// use python_humanize_rs::Date;
    /// assert_eq!(Date::from_ordinal(738838).unwrap().to_string(), "2023-11-14");
    /// ```
    pub fn from_ordinal(n: i64) -> Result<Date, Error> {
        if i32::try_from(n).is_err() {
            let bound = if n < 0 {
                "less than minimum"
            } else {
                "greater than maximum"
            };
            return Err(Error::Overflow(format!("signed integer is {bound}")));
        }
        if n < 1 {
            return Err(Error::InvalidValue("ordinal must be >= 1".into()));
        }
        let n = n - 1;
        let (n400, n) = (n / 146_097, n % 146_097);
        let (n100, n) = (n / 36_524, n % 36_524);
        let (n4, n) = (n / 1_461, n % 1_461);
        let (n1, n) = (n / 365, n % 365);
        let year = n400 * 400 + n100 * 100 + n4 * 4 + n1 + 1;
        if n1 == 4 || n100 == 4 {
            return Date::new(year as i32 - 1, 12, 31);
        }
        let mut rest = n;
        let mut month = 1u8;
        while rest >= i64::from(days_in_month(year, month)) {
            rest -= i64::from(days_in_month(year, month));
            month += 1;
        }
        Date::new(year as i32, month.into(), rest as u32 + 1)
    }

    /// `date.isocalendar()`: ISO year, week (1 to 53) and weekday (Monday 1 to Sunday 7).
    ///
    /// ```
    /// use python_humanize_rs::Date;
    /// assert_eq!(Date::new(2023, 11, 14).unwrap().isocalendar(), (2023, 46, 2));
    /// ```
    pub fn isocalendar(self) -> (i32, u32, u32) {
        let (year, week, day) = self.iso_calendar();

        (year as i32, week as u32, day as u32)
    }

    /// `date.fromisocalendar(year, week, day)`, failing with Python's `ValueError` messages for a
    /// week or a day that does not exist.
    ///
    /// ```
    /// use python_humanize_rs::Date;
    /// assert_eq!(Date::from_isocalendar(2023, 46, 2).unwrap().to_string(), "2023-11-14");
    /// ```
    pub fn from_isocalendar(year: i32, week: u32, day: u32) -> Result<Date, Error> {
        if !(1..=9999).contains(&year) {
            return Err(Error::InvalidValue(format!("Year is out of range: {year}")));
        }
        let first = week1_monday(year.into());
        let monday = first + (i64::from(week) - 1) * 7;
        if !(first..week1_monday(i64::from(year) + 1)).contains(&monday) {
            return Err(Error::InvalidValue(format!("Invalid week: {week}")));
        }
        if !(1..=7).contains(&day) {
            return Err(Error::InvalidValue(format!(
                "Invalid day: {day} (range is [1, 7])"
            )));
        }

        Date::from_ordinal(monday + i64::from(day) - 1)
    }

    /// `date.toordinal()`: 1 for January 1 of year 1.
    pub(crate) fn ordinal(self) -> i64 {
        let y = i64::from(self.year);
        days_before_year(y) + days_before_month(y, self.month) + i64::from(self.day)
    }

    fn day_of_year(self) -> i64 {
        days_before_month(self.year.into(), self.month) + i64::from(self.day)
    }

    /// `date.isocalendar()`: ISO year, week (1 to 53) and weekday (Monday 1 to Sunday 7).
    fn iso_calendar(self) -> (i64, i64, i64) {
        let mut year = i64::from(self.year);
        let today = self.ordinal();
        let mut monday = week1_monday(year);
        let (mut week, mut day) = (
            (today - monday).div_euclid(7),
            (today - monday).rem_euclid(7),
        );
        if week < 0 {
            year -= 1;
            monday = week1_monday(year);
            week = (today - monday).div_euclid(7);
            day = (today - monday).rem_euclid(7);
        } else if week >= 52 && today >= week1_monday(year + 1) {
            year += 1;
            week = 0;
        }
        (year, week + 1, day + 1)
    }

    /// `date.strftime(format)`: the C-locale (English) output, with hours, minutes and seconds
    /// zero and `%z`/`%Z` empty. See [`DateTime::strftime`] for the directives.
    ///
    /// ```
    /// use python_humanize_rs::Date;
    /// assert_eq!(Date::new(2023, 3, 5).unwrap().strftime("%-d %B, %F"), "5 March, 2023-03-05");
    /// ```
    pub fn strftime(self, format: &str) -> String {
        DateTime::from_date(self).strftime(format)
    }

    /// `date + timedelta`, using only the whole days, as Python does. Fails outside years 1 to
    /// 9999 (`OverflowError: date value out of range`).
    ///
    /// ```
    /// use python_humanize_rs::{Date, TimeDelta};
    /// let d = Date::new(2023, 11, 14).unwrap();
    /// let delta = TimeDelta::new(2, 100, 0).unwrap();
    /// assert_eq!(d.checked_add(delta).unwrap().to_string(), "2023-11-16");
    /// ```
    pub fn checked_add(self, delta: TimeDelta) -> Result<Date, Error> {
        Date::from_ordinal(self.ordinal() + delta.days()).map_err(|_| date_out_of_range())
    }

    /// `date - date`.
    fn days_between(self, other: Date) -> i64 {
        self.ordinal() - other.ordinal()
    }
}

impl std::ops::Sub for Date {
    type Output = TimeDelta;

    /// `date - date`: whole days between them.
    fn sub(self, other: Date) -> TimeDelta {
        TimeDelta {
            days: self.days_between(other),
            seconds: 0,
            microseconds: 0,
        }
    }
}

impl fmt::Display for Date {
    /// `str(date)`: `YYYY-MM-DD`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl FromStr for Date {
    type Err = Error;

    /// `date.fromisoformat(s)`: `YYYY-MM-DD` or the week date `YYYY-Www[-D]`, where no day means
    /// Monday. Both can be written without the dashes.
    fn from_str(s: &str) -> Result<Date, Error> {
        match iso_date(s) {
            Some(([year, month, day], "")) => Date::new(year as i32, month, day),
            _ => Err(invalid_iso(s)),
        }
    }
}

/// A point in time, as Python's `datetime.datetime`: naive, or with a fixed UTC offset. This crate
/// treats local time as UTC, so a naive datetime is a UTC time.
///
/// ```
/// use python_humanize_rs::DateTime;
/// let t: DateTime = "2023-11-14T22:13:20+05:30".parse().unwrap();
/// assert_eq!(t.to_naive_utc().unwrap().to_string(), "2023-11-14 16:43:20");
/// ```
#[derive(Debug, Clone, Copy)]
pub struct DateTime {
    date: Date,
    hour: u8,
    minute: u8,
    second: u8,
    microsecond: u32,
    offset: Option<i32>,
}

impl DateTime {
    /// A naive `datetime(year, month, day, hour, minute, second, microsecond)`, failing with
    /// Python's `ValueError` messages for fields out of range.
    ///
    /// ```
    /// use python_humanize_rs::DateTime;
    /// let t = DateTime::new(2023, 11, 14, 22, 13, 20, 0).unwrap();
    /// assert_eq!(t.to_string(), "2023-11-14 22:13:20");
    /// ```
    pub fn new(
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
        microsecond: u32,
    ) -> Result<DateTime, Error> {
        let date = Date::new(year, month, day)?;
        if hour > 23 {
            return Err(Error::InvalidValue("hour must be in 0..23".into()));
        }
        if minute > 59 {
            return Err(Error::InvalidValue("minute must be in 0..59".into()));
        }
        if second > 59 {
            return Err(Error::InvalidValue("second must be in 0..59".into()));
        }
        if microsecond > 999_999 {
            return Err(Error::InvalidValue(
                "microsecond must be in 0..999999".into(),
            ));
        }
        Ok(DateTime {
            date,
            hour: hour as u8,
            minute: minute as u8,
            second: second as u8,
            microsecond,
            offset: None,
        })
    }

    /// Midnight at the start of `date`, naive.
    pub fn from_date(date: Date) -> DateTime {
        DateTime {
            date,
            hour: 0,
            minute: 0,
            second: 0,
            microsecond: 0,
            offset: None,
        }
    }

    /// The same wall-clock time with a fixed UTC offset in seconds (`tzinfo=timezone(offset)`),
    /// which must be strictly within a day.
    ///
    /// ```
    /// use python_humanize_rs::DateTime;
    /// let t = DateTime::new(2023, 11, 14, 22, 13, 20, 0).unwrap().with_offset(3600).unwrap();
    /// assert_eq!(t.strftime("%z %Z"), "+0100 UTC+01:00");
    /// ```
    pub fn with_offset(self, offset_seconds: i32) -> Result<DateTime, Error> {
        if offset_seconds.unsigned_abs() >= 86_400 {
            return Err(Error::InvalidValue(
                "offset must be a timedelta strictly between -timedelta(hours=24) and timedelta(hours=24).".into(),
            ));
        }
        Ok(DateTime {
            offset: Some(offset_seconds),
            ..self
        })
    }

    /// The same wall-clock time without an offset.
    pub fn naive(self) -> DateTime {
        DateTime {
            offset: None,
            ..self
        }
    }

    /// The current time from the system clock, as a naive UTC datetime.
    pub fn now_utc() -> DateTime {
        let us = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => d.as_micros() as i128,
            Err(e) => -(e.duration().as_micros() as i128),
        };
        let epoch = i128::from(UNIX_EPOCH_ORDINAL - 1) * US_PER_DAY;
        DateTime::from_local_micros(epoch + us, None).unwrap_or_else(|| {
            DateTime::from_date(Date {
                year: 1970,
                month: 1,
                day: 1,
            })
        })
    }

    /// The date part.
    pub fn date(self) -> Date {
        self.date
    }

    /// The hour, 0 to 23.
    pub fn hour(self) -> u32 {
        self.hour.into()
    }

    /// The minute, 0 to 59.
    pub fn minute(self) -> u32 {
        self.minute.into()
    }

    /// The second, 0 to 59.
    pub fn second(self) -> u32 {
        self.second.into()
    }

    /// The microsecond, 0 to 999999.
    pub fn microsecond(self) -> u32 {
        self.microsecond
    }

    /// The UTC offset in seconds, `None` for a naive datetime.
    pub fn offset(self) -> Option<i32> {
        self.offset
    }

    /// Microseconds of wall-clock time since 0001-01-01 00:00, ignoring the offset.
    fn local_micros(self) -> i128 {
        i128::from(self.date.ordinal() - 1) * US_PER_DAY
            + i128::from(
                i64::from(self.hour) * 3600 + i64::from(self.minute) * 60 + i64::from(self.second),
            ) * US_PER_SEC
            + i128::from(self.microsecond)
    }

    /// Microseconds since 0001-01-01 00:00 UTC (a naive datetime counts as UTC).
    fn utc_micros(self) -> i128 {
        self.instant(0)
    }

    fn instant(self, local: i32) -> i128 {
        self.local_micros() - i128::from(self.offset.unwrap_or(local)) * US_PER_SEC
    }

    /// The date of this instant at UTC offset `offset`, a naive datetime read on a clock `local`
    /// seconds ahead of UTC. `None` outside years 1 to 9999.
    pub(crate) fn date_at_offset(self, offset: i32, local: i32) -> Option<Date> {
        let us = self.instant(local) + i128::from(offset) * US_PER_SEC;
        Some(DateTime::from_local_micros(us, None)?.date)
    }

    fn from_local_micros(us: i128, offset: Option<i32>) -> Option<DateTime> {
        let ordinal = us.div_euclid(US_PER_DAY) + 1;
        let date = Date::from_ordinal(i64::try_from(ordinal).ok()?).ok()?;
        let rest = us.rem_euclid(US_PER_DAY);
        let secs = (rest / US_PER_SEC) as u32;
        Some(DateTime {
            date,
            hour: (secs / 3600) as u8,
            minute: (secs / 60 % 60) as u8,
            second: (secs % 60) as u8,
            microsecond: (rest % US_PER_SEC) as u32,
            offset,
        })
    }

    /// `datetime.fromtimestamp(value.timestamp())` with local time UTC: the same instant as a
    /// naive UTC datetime (a naive datetime comes back unchanged). Fails with Python's
    /// `ValueError` when that falls outside years 1 to 9999.
    pub fn to_naive_utc(self) -> Result<DateTime, Error> {
        self.to_naive_local(0)
    }

    pub(crate) fn to_naive_local(self, local: i32) -> Result<DateTime, Error> {
        if self.offset.is_none() {
            return Ok(self);
        }
        let us = self.instant(local) + i128::from(local) * US_PER_SEC;
        DateTime::from_local_micros(us, None)
            .filter(|_| us >= US_PER_DAY)
            .ok_or_else(|| {
                let year = if us < US_PER_DAY { 0 } else { 10000 };
                Error::InvalidValue(format!("year {year} is out of range"))
            })
    }

    /// `self + delta`, failing as Python does (`OverflowError: date value out of range`)
    /// outside years 1 to 9999. The offset is kept.
    pub fn checked_add(self, delta: TimeDelta) -> Result<DateTime, Error> {
        DateTime::from_local_micros(self.local_micros() + delta.total_micros(), self.offset)
            .ok_or_else(date_out_of_range)
    }

    /// `self - delta`, failing as Python does (`OverflowError: date value out of range`)
    /// outside years 1 to 9999.
    ///
    /// ```
    /// use python_humanize_rs::{DateTime, TimeDelta};
    /// let t = DateTime::new(2023, 11, 14, 22, 13, 20, 0).unwrap();
    /// let far = TimeDelta::new(999_999_999, 0, 0).unwrap();
    /// assert_eq!(t.checked_sub(far).unwrap_err().to_string(), "date value out of range");
    /// ```
    pub fn checked_sub(self, delta: TimeDelta) -> Result<DateTime, Error> {
        DateTime::from_local_micros(self.local_micros() - delta.total_micros(), self.offset)
            .ok_or_else(date_out_of_range)
    }

    /// `datetime.strftime(format)` in the C locale, by the rules of Linux (glibc) where systems
    /// differ: `%a %A %b %B %c %C %d %D %e %f %F %g %G %h %H %I %j %k %l %m %M %n %p %P %r %R %s
    /// %S %t %T %u %U %V %w %W %x %X %y %Y %z %:z %Z %%`. The numbers take the flags `-` (no
    /// padding), `_` (spaces) and `0` (zeros). `%s` reads the time as UTC. Any other directive is
    /// copied as it is.
    ///
    /// ```
    /// use python_humanize_rs::DateTime;
    /// let t = DateTime::new(2023, 11, 4, 13, 2, 3, 45).unwrap();
    /// assert_eq!(t.strftime("%c|%I %p|%f|%j"), "Sat Nov  4 13:02:03 2023|01 PM|000045|308");
    /// assert_eq!(t.strftime("%-d %B|%_d|%-I %p|%F %R"), "4 November| 4|1 PM|2023-11-04 13:02");
    /// ```
    pub fn strftime(self, format: &str) -> String {
        self.strftime_on(0, format)
    }

    /// `datetime.isoformat()`: `YYYY-MM-DDTHH:MM:SS`, then `.ffffff` when there are microseconds
    /// and the offset when there is one.
    ///
    /// ```
    /// use python_humanize_rs::DateTime;
    /// let t = DateTime::new(2023, 11, 14, 22, 13, 20, 123).unwrap();
    /// assert_eq!(t.isoformat(), "2023-11-14T22:13:20.000123");
    /// ```
    pub fn isoformat(self) -> String {
        let mut out = format!(
            "{}T{:02}:{:02}:{:02}",
            self.date, self.hour, self.minute, self.second
        );
        if self.microsecond != 0 {
            out.push_str(&format!(".{:06}", self.microsecond));
        }
        if let Some(offset) = self.offset {
            out.push_str(&offset_text(offset, ":"));
        }

        out
    }

    pub(crate) fn strftime_on(self, local_offset: i32, format: &str) -> String {
        let mut out = String::with_capacity(format.len() + 16);
        let mut chars = format.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            let rest = chars.as_str();
            if let Some(after) = rest.strip_prefix(":z") {
                out.push_str(&self.offset_text(":"));
                chars = after.chars();
                continue;
            }
            let mut code = chars.next();
            let mut pad = None;
            while let Some('-' | '_' | '0') = code {
                pad = code;
                code = chars.next();
            }
            let mut modifier = None;
            if let Some('E' | 'O') = code {
                modifier = code;
                code = chars.next();
            }
            let plain = pad.is_none() && modifier.is_none();
            let field = match code {
                Some('z' | 'Z') if !plain => Some(Field::Text(String::new())),
                Some('f') if !plain => None,
                Some(code) if takes_modifier(code, modifier) => self.field(code, local_offset),
                _ => None,
            };
            match field {
                None => {
                    out.push('%');
                    out.push_str(&rest[..rest.len() - chars.as_str().len()]);
                }
                Some(Field::Text(text)) => out.push_str(&text),
                Some(Field::Number(n, width, fill)) => {
                    let digits = n.to_string();
                    let (width, fill) = match pad {
                        Some('-') => (0, fill),
                        Some('_') => (width, ' '),
                        Some(_) => (width, '0'),
                        None => (width, fill),
                    };
                    out.extend(std::iter::repeat_n(
                        fill,
                        width.saturating_sub(digits.len()),
                    ));
                    out.push_str(&digits);
                }
            }
        }
        out
    }

    fn offset_text(self, sep: &str) -> String {
        self.offset.map(|o| offset_text(o, sep)).unwrap_or_default()
    }

    fn field(self, code: char, local_offset: i32) -> Option<Field> {
        let DateTime {
            date,
            hour,
            minute,
            second,
            ..
        } = self;
        let weekday = date.weekday() as usize;
        let day_name = DAYS[weekday];
        let month_name = MONTHS[usize::from(date.month) - 1];
        let hour12 = if hour % 12 == 0 { 12 } else { hour % 12 };
        let half = if hour < 12 { "AM" } else { "PM" };
        let (year, month, day) = (date.year, date.month, date.day);
        let two = |n: i64| Field::Number(n, 2, '0');
        let week = |days_in: usize| two((date.day_of_year() + 6 - days_in as i64) / 7);
        Some(match code {
            'a' => Field::Text(day_name[..3].into()),
            'A' => Field::Text(day_name.into()),
            'b' | 'h' => Field::Text(month_name[..3].into()),
            'B' => Field::Text(month_name.into()),
            'c' => Field::Text(format!(
                "{} {} {day:>2} {hour:02}:{minute:02}:{second:02} {year:04}",
                &day_name[..3],
                &month_name[..3],
            )),
            'C' => two(i64::from(year / 100)),
            'd' => two(day.into()),
            'D' | 'x' => Field::Text(format!("{month:02}/{day:02}/{:02}", year % 100)),
            'e' => Field::Number(day.into(), 2, ' '),
            'f' => Field::Number(self.microsecond.into(), 6, '0'),
            'F' => Field::Text(date.to_string()),
            'g' => two(date.iso_calendar().0 % 100),
            'G' => Field::Number(date.iso_calendar().0, 4, '0'),
            'H' => two(hour.into()),
            'I' => two(hour12.into()),
            'j' => Field::Number(date.day_of_year(), 3, '0'),
            'k' => Field::Number(hour.into(), 2, ' '),
            'l' => Field::Number(hour12.into(), 2, ' '),
            'm' => two(month.into()),
            'M' => two(minute.into()),
            'n' => Field::Text("\n".into()),
            'p' => Field::Text(half.into()),
            'P' => Field::Text(half.to_lowercase()),
            'r' => Field::Text(format!("{hour12:02}:{minute:02}:{second:02} {half}")),
            'R' => Field::Text(format!("{hour:02}:{minute:02}")),
            's' => {
                let days = date.ordinal() - UNIX_EPOCH_ORDINAL;
                let clock = i64::from(hour) * 3600 + i64::from(minute) * 60 + i64::from(second);
                Field::Number(days * 86_400 + clock - i64::from(local_offset), 1, '0')
            }
            'S' => two(second.into()),
            't' => Field::Text("\t".into()),
            'T' | 'X' => Field::Text(format!("{hour:02}:{minute:02}:{second:02}")),
            'u' => Field::Number(weekday as i64 + 1, 1, '0'),
            'U' => week((weekday + 1) % 7),
            'V' => two(date.iso_calendar().1),
            'w' => Field::Number((weekday as i64 + 1) % 7, 1, '0'),
            'W' => week(weekday),
            'y' => two(i64::from(year % 100)),
            'Y' => Field::Number(year.into(), 4, '0'),
            'z' => Field::Text(self.offset_text("")),
            'Z' => Field::Text(match self.offset {
                Some(0) => "UTC".into(),
                Some(o) => format!("UTC{}", offset_text(o, ":")),
                None => String::new(),
            }),
            '%' => Field::Text("%".into()),
            _ => return None,
        })
    }
}

impl std::ops::Sub for DateTime {
    type Output = TimeDelta;

    /// `datetime - datetime`, comparing the instants (a naive datetime counts as UTC).
    fn sub(self, other: DateTime) -> TimeDelta {
        let us = self.utc_micros() - other.utc_micros();
        TimeDelta::from_micros(us).unwrap_or(TimeDelta::ZERO)
    }
}

impl PartialEq for DateTime {
    fn eq(&self, other: &Self) -> bool {
        self.utc_micros() == other.utc_micros()
    }
}

impl Eq for DateTime {}

impl PartialOrd for DateTime {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for DateTime {
    /// By instant, as Python compares aware datetimes (a naive datetime counts as UTC).
    fn cmp(&self, other: &Self) -> Ordering {
        self.utc_micros().cmp(&other.utc_micros())
    }
}

impl Hash for DateTime {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.utc_micros().hash(state);
    }
}

impl fmt::Display for DateTime {
    /// `str(datetime)`: `YYYY-MM-DD HH:MM:SS`, then `.ffffff` when there are microseconds and
    /// the offset (`+HH:MM`) when there is one.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {:02}:{:02}:{:02}",
            self.date, self.hour, self.minute, self.second
        )?;
        if self.microsecond != 0 {
            write!(f, ".{:06}", self.microsecond)?;
        }
        if let Some(offset) = self.offset {
            f.write_str(&offset_text(offset, ":"))?;
        }
        Ok(())
    }
}

impl From<Date> for DateTime {
    fn from(date: Date) -> DateTime {
        DateTime::from_date(date)
    }
}

impl FromStr for DateTime {
    type Err = Error;

    /// `datetime.fromisoformat(s)`: a date as [`Date`] reads it, alone or followed by any one
    /// character and `HH[:MM[:SS[.ffffff]]]`, then nothing, `Z` or `+HH[:MM[:SS]]`. The colons can
    /// be left out, a comma can stand for the point, and digits after the sixth of a fraction are
    /// cut. An offset with a fraction fails.
    fn from_str(s: &str) -> Result<DateTime, Error> {
        let ([year, month, day], [hour, minute, second, microsecond], offset) =
            iso_datetime(s).ok_or_else(|| invalid_iso(s))?;
        let t = DateTime::new(year as i32, month, day, hour, minute, second, microsecond)?;
        match offset {
            Some(seconds) => t.with_offset(seconds),
            None => Ok(t),
        }
    }
}

fn invalid_iso(s: &str) -> Error {
    Error::InvalidValue(format!(
        "Invalid isoformat string: {}",
        crate::text::str_repr(s)
    ))
}

fn digits(text: &[u8]) -> Option<u32> {
    text.iter().try_fold(0, |n, c| {
        c.is_ascii_digit().then(|| n * 10 + u32::from(c - b'0'))
    })
}

fn iso_date(s: &str) -> Option<([u32; 3], &str)> {
    let run = |text: &[u8]| text.iter().take_while(|c| c.is_ascii_digit()).count();
    let (year, rest) = s.as_bytes().split_at_checked(4)?;
    let year = digits(year)?;
    let (date, rest) = match rest {
        [b'-', b'W', a, b, b'-', day, rest @ ..] if run(rest) == 0 => {
            (week_date(year, [*a, *b], *day)?, rest)
        }
        [b'W', a, b, day @ b'0'..=b'9', rest @ ..] if run(rest) == 0 || run(rest) % 2 == 1 => {
            (week_date(year, [*a, *b], *day)?, rest)
        }
        [b'-', b'W', a, b, rest @ ..] | [b'W', a, b, rest @ ..] => {
            (week_date(year, [*a, *b], b'1')?, rest)
        }
        [b'-', a, b, b'-', c, d, rest @ ..] | [a, b, c, d, rest @ ..] => {
            ([year, digits(&[*a, *b])?, digits(&[*c, *d])?], rest)
        }
        _ => return None,
    };
    Some((date, s.get(s.len() - rest.len()..)?))
}

fn week_date(year: u32, week: [u8; 2], day: u8) -> Option<[u32; 3]> {
    let (week, day) = (digits(&week)?, digits(&[day])?);
    let date = Date::from_isocalendar(year as i32, week, day).ok()?;
    Some([date.year as u32, date.month(), date.day()])
}

fn iso_clock(text: &[u8]) -> Option<[u32; 3]> {
    let [hour, minute, second] = match *text {
        [a, b] => [[a, b], *b"00", *b"00"],
        [a, b, b':', c, d] | [a, b, c, d] => [[a, b], [c, d], *b"00"],
        [a, b, b':', c, d, b':', e, f] | [a, b, c, d, e, f] => [[a, b], [c, d], [e, f]],
        _ => return None,
    };
    Some([digits(&hour)?, digits(&minute)?, digits(&second)?])
}

fn iso_fraction(text: &[u8]) -> Option<u32> {
    if text.is_empty() || !text.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let kept = &text[..text.len().min(6)];
    Some(digits(kept)? * 10u32.pow(6 - kept.len() as u32))
}

fn iso_datetime(s: &str) -> Option<([u32; 3], [u32; 4], Option<i32>)> {
    let (date, rest) = iso_date(s)?;
    let mut rest = rest.chars();
    if rest.next().is_none() {
        return Some((date, [0; 4], None));
    }
    let rest = rest.as_str();
    let (time, zone) = rest.split_at(rest.find(['+', '-', 'Z']).unwrap_or(rest.len()));
    let (clock, microsecond) = match time.split_once(['.', ',']) {
        Some((clock, fraction)) if clock.len() > 4 => (clock, iso_fraction(fraction.as_bytes())?),
        Some(_) => return None,
        None => (time, 0),
    };
    let [hour, minute, second] = iso_clock(clock.as_bytes())?;
    let offset = match zone.as_bytes() {
        [] => None,
        b"Z" => Some(0),
        [sign @ (b'+' | b'-'), zone @ ..] => {
            let [hour, minute, second] = iso_clock(zone)?;
            let seconds = (hour * 3600 + minute * 60 + second) as i32;
            Some(if *sign == b'-' { -seconds } else { seconds })
        }
        _ => return None,
    };
    Some((date, [hour, minute, second, microsecond], offset))
}

fn offset_text(offset: i32, sep: &str) -> String {
    let sign = if offset < 0 { '-' } else { '+' };
    let o = offset.unsigned_abs();
    let mut out = format!("{sign}{:02}{sep}{:02}", o / 3600, o / 60 % 60);
    if o % 60 != 0 {
        out.push_str(&format!("{sep}{:02}", o % 60));
    }
    out
}

enum Field {
    Text(String),
    Number(i64, usize, char),
}

fn takes_modifier(code: char, modifier: Option<char>) -> bool {
    match modifier {
        None => true,
        Some('E') => "cCnpPrRstTuxXyY".contains(code),
        Some(_) => "bBCdeghGHIjklmMnpPrRsStTuUVwWy".contains(code),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX_ORDINAL: i64 = 3_652_059;

    #[test]
    fn ordinals_round_trip() {
        for n in [1, 59, 60, 365, 366, 719_163, 738_838, MAX_ORDINAL] {
            assert_eq!(Date::from_ordinal(n).unwrap().ordinal(), n);
        }
        assert_eq!(Date::new(1970, 1, 1).unwrap().ordinal(), UNIX_EPOCH_ORDINAL);
        assert_eq!(Date::new(9999, 12, 31).unwrap().ordinal(), MAX_ORDINAL);
    }

    #[test]
    fn iso_weeks() {
        let d = Date::new(2023, 1, 1).unwrap();
        assert_eq!(d.strftime("%G %V %u %U %W"), "2022 52 7 01 00");
        let d = Date::new(1, 1, 5).unwrap();
        assert_eq!(
            d.strftime("%Y|%G|%j|%U|%W|%u|%V|%w"),
            "0001|0001|005|00|01|5|01|5"
        );
    }

    #[test]
    fn fromisoformat_compact_offset_hhmm() {
        let t: DateTime = "2023-11-14T22:13:20+0000".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:20+00:00");
        let t: DateTime = "2023-11-14T22:13:20+0530".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:20+05:30");
        let t: DateTime = "2023-11-14T22:13:20-0500".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:20-05:00");
        assert!("2023-11-14T22:13:20+00:00".parse::<DateTime>().is_ok());
    }

    #[test]
    fn fromisoformat_compact_offset_hh() {
        let t: DateTime = "2023-11-14T22:13:20+00".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:20+00:00");
        let t: DateTime = "2023-11-14T22:13:20+05".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:20+05:00");
        assert!("2023-11-14T22:13:20+05:30".parse::<DateTime>().is_ok());
    }

    #[test]
    fn fromisoformat_compact_offset_hhmmss() {
        let t: DateTime = "2023-11-14T22:13:20+000000".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:20+00:00");
        let t: DateTime = "2023-11-14T12:00:00+053059".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 12:00:00+05:30:59");
        assert!("2023-11-14T22:13:20+00:00:00".parse::<DateTime>().is_ok());
    }

    #[test]
    fn fromisoformat_compact_date() {
        let t: DateTime = "20231114".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 00:00:00");
        let t: DateTime = "20231114T22:13:20".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:20");
        assert!("2023-11-14T22:13:20".parse::<DateTime>().is_ok());
    }

    #[test]
    fn date_fromisoformat_compact() {
        let d: Date = "20231114".parse().unwrap();
        assert_eq!(d.to_string(), "2023-11-14");
        assert_eq!(
            "2023-11-14".parse::<Date>().unwrap().to_string(),
            "2023-11-14"
        );
        assert!("20231140".parse::<Date>().is_err());
    }

    #[test]
    fn fromisoformat_compact_hms() {
        let t: DateTime = "2023-11-14T221320".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:20");
        let t: DateTime = "2023-11-14T221320.123".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:20.123000");
        assert!("2023-11-14T22:13:20".parse::<DateTime>().is_ok());
    }

    #[test]
    fn fromisoformat_compact_hm() {
        let t: DateTime = "2023-11-14T2213".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:00");
        assert!("2023-11-14T22:13".parse::<DateTime>().is_ok());
        assert!("2023-11-14T22:13:20".parse::<DateTime>().is_ok());
    }

    #[test]
    fn fromisoformat_lowercase_t() {
        let t: DateTime = "2023-11-14t22:13:20".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:20");
        assert!("2023-11-14T22:13:20".parse::<DateTime>().is_ok());
        assert!("2023-11-14 22:13:20".parse::<DateTime>().is_ok());
    }

    #[test]
    fn fromisoformat_comma_fraction() {
        let t: DateTime = "2023-11-14T22:13:20,123456".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:20.123456");
        let t: DateTime = "2023-11-14T22:13:20.123".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:20.123000");
    }

    #[test]
    fn fromisoformat_extra_fraction_digits() {
        let t: DateTime = "2023-11-14T22:13:20.1234567".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:20.123456");
        let t: DateTime = "2023-11-14T22:13:20.12345678".parse().unwrap();
        assert_eq!(t.to_string(), "2023-11-14 22:13:20.123456");
        assert!("2023-11-14T22:13:20.123456".parse::<DateTime>().is_ok());
    }

    #[test]
    fn fromisoformat_text_that_is_no_offset() {
        for zone in ["Z05:00", "Z0530", "Z05", "ZZ", "z", "+1é2", "+0é301"] {
            let s = format!("2023-11-14T22:13:20{zone}");
            assert_eq!(
                s.parse::<DateTime>().unwrap_err().to_string(),
                format!("Invalid isoformat string: '{s}'")
            );
        }
    }

    #[test]
    fn fromisoformat_week_dates() {
        for (text, day) in [
            ("2023-W46-2", "2023-11-14"),
            ("2023W462", "2023-11-14"),
            ("2023-W46", "2023-11-13"),
            ("2023W46", "2023-11-13"),
            ("2020-W53-7", "2021-01-03"),
            ("2025-W01-1", "2024-12-30"),
        ] {
            assert_eq!(text.parse::<Date>().unwrap().to_string(), day);
            let t: DateTime = text.parse().unwrap();
            assert_eq!(t.to_string(), format!("{day} 00:00:00"));
            let t: DateTime = format!("{text}T221320Z").parse().unwrap();
            assert_eq!(t.to_string(), format!("{day} 22:13:20+00:00"));
        }
        for text in [
            "2023-W00-1",
            "2023-W53-1",
            "2023-W46-0",
            "2023-W46-8",
            "2023-W462",
            "2023W46-2",
            "2023-W4",
            "2023-w46-2",
            "0000-W01-1",
        ] {
            assert!(text.parse::<Date>().is_err(), "{text}");
            assert!(text.parse::<DateTime>().is_err(), "{text}");
        }
    }

    #[test]
    fn fromisoformat_any_separator() {
        for (text, read) in [
            ("2023-11-14_22:13", "2023-11-14 22:13:00"),
            ("2023-11-14é22:13", "2023-11-14 22:13:00"),
            ("20231114-221320", "2023-11-14 22:13:20"),
            ("20231114122", "2023-11-14 22:00:00"),
            ("2023-W46-2 22:13", "2023-11-14 22:13:00"),
            ("2023-W46-22:13", "2023-11-13 22:13:00"),
            ("2023W46-2213", "2023-11-13 22:13:00"),
            ("2023W46€22", "2023-11-13 22:00:00"),
            ("2023W46222:13", "2023-11-13 22:13:00"),
            ("2023W462022", "2023-11-14 22:00:00"),
        ] {
            assert_eq!(text.parse::<DateTime>().unwrap().to_string(), read);
        }
    }

    #[test]
    fn fromisoformat_times() {
        for (time, read) in [
            ("22", "22:00:00"),
            ("22+05", "22:00:00+05:00"),
            ("22:13.5", "22:13:00.500000"),
            ("221320,5-053015", "22:13:20.500000-05:30:15"),
        ] {
            let t: DateTime = format!("2023-11-14T{time}").parse().unwrap();
            assert_eq!(t.to_string(), format!("2023-11-14 {read}"));
        }
        for time in [
            "",
            "2",
            "221",
            "22:1",
            "22:1320",
            "2213:20",
            "22.5",
            "2213.5",
            "22:13:20.",
            "22:13:20.1a",
            "22:13:20.1234567a",
            "22:13:20+",
            "22:13:20+5",
            "22:13:20+05:3015",
            "22:13:20+0530:15",
            "22:13:20+05:30:15.5",
        ] {
            let s = format!("2023-11-14T{time}");
            assert_eq!(
                s.parse::<DateTime>().unwrap_err().to_string(),
                format!("Invalid isoformat string: '{s}'")
            );
        }
    }

    #[test]
    fn timedelta_display() {
        assert_eq!(
            TimeDelta::new(1, 90, 0).unwrap().to_string(),
            "1 day, 0:01:30"
        );
        assert_eq!(TimeDelta::from_secs(5).unwrap().to_string(), "0:00:05");
        assert_eq!(
            TimeDelta::new(2, 0, 0).unwrap().to_string(),
            "2 days, 0:00:00"
        );
        assert_eq!(
            TimeDelta::new(0, 0, 3).unwrap().to_string(),
            "0:00:00.000003"
        );
        assert_eq!(
            TimeDelta::new(-1, 5, 0).unwrap().to_string(),
            "-1 day, 0:00:05"
        );
        assert_eq!(
            TimeDelta::from_secs(-1).unwrap().to_string(),
            "-1 day, 23:59:59"
        );
        assert_eq!(TimeDelta::ZERO.to_string(), "0:00:00");
    }

    #[test]
    fn timedelta_from_days() {
        let d = TimeDelta::from_days(2).unwrap();
        assert_eq!((d.days(), d.seconds(), d.microseconds()), (2, 0, 0));
        assert_eq!(TimeDelta::from_days(-3).unwrap().days(), -3);
        assert_eq!(
            TimeDelta::from_days(1_000_000_000).unwrap_err().to_string(),
            "days=1000000000; must have magnitude <= 999999999"
        );
    }

    #[test]
    fn timedelta_from_weeks() {
        let d = TimeDelta::from_weeks(1).unwrap();
        assert_eq!((d.days(), d.seconds()), (7, 0));
        assert_eq!(TimeDelta::from_weeks(-1).unwrap().days(), -7);
        assert!(TimeDelta::from_weeks(i64::MAX).is_err());
    }

    #[test]
    fn timedelta_from_hours() {
        let d = TimeDelta::from_hours(1).unwrap();
        assert_eq!((d.days(), d.seconds()), (0, 3600));
        let d = TimeDelta::from_hours(25).unwrap();
        assert_eq!((d.days(), d.seconds()), (1, 3600));
        assert_eq!(TimeDelta::from_hours(-1).unwrap().seconds(), 82800);
    }

    #[test]
    fn timedelta_from_minutes() {
        let d = TimeDelta::from_minutes(90).unwrap();
        assert_eq!((d.days(), d.seconds()), (0, 5400));
        let d = TimeDelta::from_minutes(24 * 60).unwrap();
        assert_eq!(d.days(), 1);
        assert_eq!(TimeDelta::from_minutes(-1).unwrap().seconds(), 86340);
    }

    #[test]
    fn timedelta_from_millis() {
        let d = TimeDelta::from_millis(1500).unwrap();
        assert_eq!((d.seconds(), d.microseconds()), (1, 500_000));
        let d = TimeDelta::from_millis(-2500).unwrap();
        assert_eq!(
            (d.days(), d.seconds(), d.microseconds()),
            (-1, 86397, 500_000)
        );
        assert_eq!(TimeDelta::from_millis(0).unwrap(), TimeDelta::ZERO);
    }

    #[test]
    fn timedelta_total_seconds() {
        assert_eq!(TimeDelta::new(1, 90, 0).unwrap().total_seconds(), 86490.0);
        assert_eq!(TimeDelta::from_secs(5).unwrap().total_seconds(), 5.0);
        assert_eq!(TimeDelta::new(0, 0, 3).unwrap().total_seconds(), 3e-6);
        assert_eq!(TimeDelta::from_secs(-1).unwrap().total_seconds(), -1.0);
        let longest = TimeDelta::from_days(999_999_999).unwrap();
        assert_eq!(longest.total_seconds(), 86_399_999_913_600.0);
        assert_eq!(
            TimeDelta::from_days(-201_384_096).unwrap().total_seconds(),
            -17_399_585_894_400.0
        );
    }

    #[test]
    fn timedelta_checked_add() {
        let a = TimeDelta::new(1, 90, 0).unwrap();
        let b = TimeDelta::new(0, 7200, 0).unwrap();
        let s = a.checked_add(b).unwrap();
        assert_eq!((s.days(), s.seconds()), (1, 7290));
        let max = TimeDelta::new(999_999_999, 0, 0).unwrap();
        assert_eq!(
            max.checked_add(TimeDelta::new(1, 0, 0).unwrap())
                .unwrap_err()
                .to_string(),
            "days=1000000000; must have magnitude <= 999999999"
        );
    }

    #[test]
    fn timedelta_checked_sub() {
        let a = TimeDelta::new(1, 90, 0).unwrap();
        let b = TimeDelta::new(0, 7200, 0).unwrap();
        let s = a.checked_sub(b).unwrap();
        assert_eq!((s.days(), s.seconds()), (0, 22 * 3600 + 90));
        let min = TimeDelta::new(-999_999_999, 0, 0).unwrap();
        assert_eq!(
            min.checked_sub(TimeDelta::new(1, 0, 0).unwrap())
                .unwrap_err()
                .to_string(),
            "days=-1000000000; must have magnitude <= 999999999"
        );
    }

    #[test]
    fn timedelta_checked_mul() {
        let d = TimeDelta::new(1, 90, 0).unwrap();
        let s = d.checked_mul(2).unwrap();
        assert_eq!((s.days(), s.seconds()), (2, 180));
        assert_eq!(d.checked_mul(0).unwrap(), TimeDelta::ZERO);
        assert_eq!(d.checked_mul(-1).unwrap().days(), -2);
        let day = TimeDelta::new(1, 0, 0).unwrap();
        assert!(day.checked_mul(2_000_000_000).is_err());
    }

    #[test]
    fn timedelta_from_micros() {
        let d = TimeDelta::from_micros(3).unwrap();
        assert_eq!((d.days(), d.seconds(), d.microseconds()), (0, 0, 3));
        let d = TimeDelta::from_micros(-1).unwrap();
        assert_eq!(
            (d.days(), d.seconds(), d.microseconds()),
            (-1, 86399, 999_999)
        );
        assert_eq!(TimeDelta::from_micros(1_500_000).unwrap().seconds(), 1);
    }

    #[test]
    fn timedelta_checked_neg() {
        let d = TimeDelta::new(1, 90, 0).unwrap();
        let n = d.checked_neg().unwrap();
        assert_eq!((n.days(), n.seconds()), (-2, 86310));
        assert_eq!(TimeDelta::ZERO.checked_neg().unwrap(), TimeDelta::ZERO);
        assert_eq!(
            TimeDelta::from_days(-999_999_999)
                .unwrap()
                .checked_neg()
                .unwrap()
                .days(),
            999_999_999
        );
    }

    #[test]
    fn timedelta_checked_div() {
        let d = TimeDelta::new(1, 90, 0).unwrap();
        let half = d.checked_div(2).unwrap();
        assert_eq!((half.days(), half.seconds()), (0, 12 * 3600 + 45));
        let n = d.checked_div(-2).unwrap();
        assert_eq!((n.days(), n.seconds()), (-1, 11 * 3600 + 59 * 60 + 15));
        assert_eq!(
            d.checked_div(0).unwrap_err().python_exception(),
            "ZeroDivisionError"
        );
        assert_eq!(
            d.checked_div(0).unwrap_err().to_string(),
            "integer division or modulo by zero"
        );
        assert_eq!(
            TimeDelta::from_micros(5)
                .unwrap()
                .checked_div(2)
                .unwrap()
                .microseconds(),
            2
        );
    }

    #[test]
    fn timedelta_checked_div_rounds_down() {
        for (us, n, floor) in [
            (5, 2, 2),
            (-5, 2, -3),
            (5, -2, -3),
            (-5, -2, 2),
            (6, -2, -3),
        ] {
            let d = TimeDelta::from_micros(us).unwrap();
            assert_eq!(
                d.checked_div(n).unwrap(),
                TimeDelta::from_micros(floor).unwrap(),
                "{us} // {n}"
            );
        }
        let least = TimeDelta::from_days(-999_999_999).unwrap();
        assert_eq!(least.checked_div(-1).unwrap().days(), 999_999_999);
        assert_eq!(least.checked_div(i64::MIN).unwrap().microseconds(), 9);
    }

    #[test]
    fn date_isoweekday() {
        assert_eq!(Date::new(2023, 11, 13).unwrap().isoweekday(), 1);
        assert_eq!(Date::new(2023, 11, 14).unwrap().isoweekday(), 2);
        assert_eq!(Date::new(2023, 11, 19).unwrap().isoweekday(), 7);
        assert_eq!(Date::new(2023, 11, 14).unwrap().weekday(), 1);
    }

    #[test]
    fn date_to_ordinal() {
        assert_eq!(Date::new(1, 1, 1).unwrap().to_ordinal(), 1);
        assert_eq!(Date::new(2023, 11, 14).unwrap().to_ordinal(), 738838);
        assert_eq!(Date::new(9999, 12, 31).unwrap().to_ordinal(), 3_652_059);
    }

    #[test]
    fn date_from_ordinal() {
        assert_eq!(Date::from_ordinal(1).unwrap().to_string(), "0001-01-01");
        assert_eq!(
            Date::from_ordinal(738838).unwrap().to_string(),
            "2023-11-14"
        );
        assert_eq!(
            Date::from_ordinal(0).unwrap_err().to_string(),
            "ordinal must be >= 1"
        );
        assert_eq!(
            Date::from_ordinal(3_652_060).unwrap_err().to_string(),
            "year 10000 is out of range"
        );
    }

    #[test]
    fn date_from_ordinal_far_away() {
        for (n, exception, message) in [
            (3_652_425, "ValueError", "year 10000 is out of range"),
            (3_652_426, "ValueError", "year 10001 is out of range"),
            (2_147_483_647, "ValueError", "year 5879611 is out of range"),
            (-2_147_483_648, "ValueError", "ordinal must be >= 1"),
            (
                2_147_483_648,
                "OverflowError",
                "signed integer is greater than maximum",
            ),
            (
                -2_147_483_649,
                "OverflowError",
                "signed integer is less than minimum",
            ),
            (
                i64::MAX,
                "OverflowError",
                "signed integer is greater than maximum",
            ),
            (
                i64::MIN,
                "OverflowError",
                "signed integer is less than minimum",
            ),
        ] {
            let e = Date::from_ordinal(n).unwrap_err();
            assert_eq!(
                (e.python_exception(), e.to_string().as_str()),
                (exception, message)
            );
        }
    }

    #[test]
    fn date_isocalendar() {
        assert_eq!(
            Date::new(2023, 11, 14).unwrap().isocalendar(),
            (2023, 46, 2)
        );
        assert_eq!(Date::new(2023, 1, 1).unwrap().isocalendar(), (2022, 52, 7));
        assert_eq!(Date::new(2024, 12, 30).unwrap().isocalendar(), (2025, 1, 1));
    }

    #[test]
    fn date_from_isocalendar() {
        assert_eq!(
            Date::from_isocalendar(2023, 46, 2).unwrap().to_string(),
            "2023-11-14"
        );
        assert_eq!(
            Date::from_isocalendar(2020, 53, 7).unwrap().to_string(),
            "2021-01-03"
        );
        assert_eq!(
            Date::from_isocalendar(2023, 53, 1).unwrap_err().to_string(),
            "Invalid week: 53"
        );
        assert_eq!(
            Date::from_isocalendar(2023, 46, 8).unwrap_err().to_string(),
            "Invalid day: 8 (range is [1, 7])"
        );
        assert_eq!(
            Date::from_isocalendar(0, 1, 1).unwrap_err().to_string(),
            "Year is out of range: 0"
        );
    }

    #[test]
    fn date_from_isocalendar_checks_in_order() {
        for (year, week, day, message) in [
            (10_000, 54, 8, "Year is out of range: 10000"),
            (2023, 54, 8, "Invalid week: 54"),
            (2023, 53, 0, "Invalid week: 53"),
            (2023, 0, 0, "Invalid week: 0"),
            (2020, 53, 0, "Invalid day: 0 (range is [1, 7])"),
            (9999, 52, 6, "year 10000 is out of range"),
        ] {
            assert_eq!(
                Date::from_isocalendar(year, week, day)
                    .unwrap_err()
                    .to_string(),
                message
            );
        }
    }

    #[test]
    fn date_isocalendar_round_trip() {
        for (year, month, day) in [(1, 1, 1), (2020, 12, 31), (2021, 1, 3), (9999, 12, 31)] {
            let d = Date::new(year, month, day).unwrap();
            let (year, week, day) = d.isocalendar();
            assert_eq!(Date::from_isocalendar(year, week, day).unwrap(), d);
        }
    }

    #[test]
    fn datetime_isoformat() {
        let t = DateTime::new(2023, 11, 14, 22, 13, 20, 0).unwrap();
        assert_eq!(t.isoformat(), "2023-11-14T22:13:20");
        assert_eq!(t.to_string(), "2023-11-14 22:13:20");
        let t = DateTime::new(2023, 11, 14, 22, 13, 20, 123).unwrap();
        assert_eq!(t.isoformat(), "2023-11-14T22:13:20.000123");
        let t = t.with_offset(5 * 3600 + 30 * 60).unwrap();
        assert_eq!(t.isoformat(), "2023-11-14T22:13:20.000123+05:30");
    }

    #[test]
    fn date_checked_add() {
        let d = Date::new(2023, 11, 14).unwrap();
        let delta = TimeDelta::new(2, 100, 0).unwrap();
        assert_eq!(d.checked_add(delta).unwrap().to_string(), "2023-11-16");
        assert_eq!(
            d.checked_add(TimeDelta::new(999_999_999, 0, 0).unwrap())
                .unwrap_err()
                .to_string(),
            "date value out of range"
        );
        assert_eq!(
            Date::new(1, 1, 1)
                .unwrap()
                .checked_add(TimeDelta::from_days(-1).unwrap())
                .unwrap_err()
                .to_string(),
            "date value out of range"
        );
    }
}
