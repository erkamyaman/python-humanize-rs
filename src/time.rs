//! Port of humanize's `src/humanize/time.py`: durations and dates in words.

use std::fmt;
use std::str::FromStr;

use crate::datetime::{Date, DateTime, TimeDelta};
use crate::number::check_finite;
use crate::pyfmt::{Arg, parse_float, percent};
use crate::text::number_text;
use crate::{Error, Locale};

/// A unit of time, smallest first, as humanize's `Unit`.
///
/// It parses from its name in any case, as humanize looks names up:
///
/// ```
/// use python_humanize_rs::Unit;
/// assert_eq!("Hours".parse::<Unit>().unwrap(), Unit::Hours);
/// assert_eq!("weeks".parse::<Unit>().unwrap_err().to_string(), "'WEEKS'");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unit {
    /// Microseconds.
    Microseconds,
    /// Milliseconds.
    Milliseconds,
    /// Seconds.
    Seconds,
    /// Minutes.
    Minutes,
    /// Hours.
    Hours,
    /// Days.
    Days,
    /// Months (30.5 days).
    Months,
    /// Years (365 days).
    Years,
}

impl Unit {
    const ALL: [Unit; 8] = [
        Unit::Microseconds,
        Unit::Milliseconds,
        Unit::Seconds,
        Unit::Minutes,
        Unit::Hours,
        Unit::Days,
        Unit::Months,
        Unit::Years,
    ];

    fn name(self) -> &'static str {
        match self {
            Unit::Microseconds => "microseconds",
            Unit::Milliseconds => "milliseconds",
            Unit::Seconds => "seconds",
            Unit::Minutes => "minutes",
            Unit::Hours => "hours",
            Unit::Days => "days",
            Unit::Months => "months",
            Unit::Years => "years",
        }
    }
}

impl fmt::Display for Unit {
    /// The unit's name in lower case (`seconds`).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Unit {
    type Err = Error;

    /// `Unit[name.upper()]`: fails with [`Error::UnknownUnit`] (Python's `KeyError`).
    fn from_str(name: &str) -> Result<Unit, Error> {
        let upper = name.to_uppercase();
        Unit::ALL
            .into_iter()
            .find(|u| u.name().to_uppercase() == upper)
            .ok_or(Error::UnknownUnit(upper))
    }
}

/// Options of [`naturaldelta`].
#[derive(Debug, Clone, PartialEq)]
pub struct NaturalDeltaOptions {
    /// Say months (of 30.5 days) between days and years. Default `true`.
    pub months: bool,
    /// The smallest unit to use: seconds, milliseconds or microseconds. Default
    /// [`Unit::Seconds`].
    pub minimum_unit: Unit,
}

impl Default for NaturalDeltaOptions {
    fn default() -> Self {
        NaturalDeltaOptions {
            months: true,
            minimum_unit: Unit::Seconds,
        }
    }
}

/// What [`naturaltime`] describes: a point in time, a time distance back from now (negative for
/// the future), or a number of seconds (rounded half-even, in the tense `future` gives).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TimeValue {
    /// A point in time. Without a UTC offset it is on the local clock
    /// ([`NaturalTimeOptions::local_offset`]).
    DateTime(DateTime),
    /// How long ago: `now - delta` is the point in time.
    TimeDelta(TimeDelta),
    /// A number of seconds, past unless `future` is set.
    Seconds(f64),
}

impl From<DateTime> for TimeValue {
    fn from(v: DateTime) -> Self {
        TimeValue::DateTime(v)
    }
}

impl From<TimeDelta> for TimeValue {
    fn from(v: TimeDelta) -> Self {
        TimeValue::TimeDelta(v)
    }
}

impl From<f64> for TimeValue {
    fn from(v: f64) -> Self {
        TimeValue::Seconds(v)
    }
}

impl From<i64> for TimeValue {
    fn from(v: i64) -> Self {
        TimeValue::Seconds(v as f64)
    }
}

/// Options of [`naturaltime`].
#[derive(Debug, Clone, PartialEq)]
pub struct NaturalTimeOptions {
    /// For a number of seconds, say it is in the future ("from now"); ignored for datetimes and
    /// timedeltas, whose tense comes from the time. Default `false`.
    pub future: bool,
    /// Say months (of 30.5 days) between days and years. Default `true`.
    pub months: bool,
    /// The smallest unit to use: seconds, milliseconds or microseconds. Default
    /// [`Unit::Seconds`].
    pub minimum_unit: Unit,
    /// The time the value is relative to. Default `None`: the system clock.
    pub when: Option<DateTime>,
    /// How many seconds the local clock is ahead of UTC (`-18_000` in New York in winter). The
    /// value and `when` are on that clock when they have no UTC offset of their own. Python
    /// asks the machine for its time zone; this crate cannot. Default `0`: they are UTC.
    pub local_offset: i32,
}

impl Default for NaturalTimeOptions {
    fn default() -> Self {
        NaturalTimeOptions {
            future: false,
            months: true,
            minimum_unit: Unit::Seconds,
            when: None,
            local_offset: 0,
        }
    }
}

/// A day for [`naturalday`] and [`naturaldate`]: a date, or a datetime. The datetime's own UTC
/// offset decides which day is today, or else the local clock's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Day {
    /// A calendar date.
    Date(Date),
    /// The date part of a datetime.
    DateTime(DateTime),
}

impl From<Date> for Day {
    fn from(v: Date) -> Self {
        Day::Date(v)
    }
}

impl From<DateTime> for Day {
    fn from(v: DateTime) -> Self {
        Day::DateTime(v)
    }
}

/// Options of [`naturalday`].
#[derive(Debug, Clone, PartialEq)]
pub struct NaturalDayOptions {
    /// The `strftime` format for days other than yesterday, today and tomorrow. Default
    /// `"%b %d"`.
    pub format: String,
    /// The current time. Default `None`: the system clock.
    pub now: Option<DateTime>,
    /// How many seconds the local clock is ahead of UTC (`-18_000` in New York in winter). It
    /// decides which day is today, and `now` is on that clock when it has no UTC offset of its
    /// own. Python asks the machine for its time zone; this crate cannot. Default `0`: UTC.
    pub local_offset: i32,
}

impl Default for NaturalDayOptions {
    fn default() -> Self {
        NaturalDayOptions {
            format: "%b %d".into(),
            now: None,
            local_offset: 0,
        }
    }
}

/// Options of [`naturaldate`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NaturalDateOptions {
    /// The current time. Default `None`: the system clock.
    pub now: Option<DateTime>,
    /// How many seconds the local clock is ahead of UTC, as in
    /// [`NaturalDayOptions::local_offset`]. Default `0`: UTC.
    pub local_offset: i32,
}

/// Options of [`precisedelta`].
#[derive(Debug, Clone, PartialEq)]
pub struct PreciseDeltaOptions {
    /// The smallest unit to use; its amount may be fractional. Default [`Unit::Seconds`].
    pub minimum_unit: Unit,
    /// Units not to use; their time goes to the next smaller unit. Default empty.
    pub suppress: Vec<Unit>,
    /// The printf-style format of a fractional amount of the smallest unit. Default `"%0.2f"`.
    pub format: String,
    /// The current time, which humanize subtracts the value from (failing with
    /// `OverflowError` when that leaves years 1 to 9999). Default `None`: the system clock, as
    /// UTC.
    pub now: Option<DateTime>,
}

impl Default for PreciseDeltaOptions {
    fn default() -> Self {
        PreciseDeltaOptions {
            minimum_unit: Unit::Seconds,
            suppress: Vec::new(),
            format: "%0.2f".into(),
            now: None,
        }
    }
}

/// [`Locale::naturaldelta`] in English.
///
/// ```
/// use python_humanize_rs::{naturaldelta, NaturalDeltaOptions, TimeDelta};
/// let d = TimeDelta::from_secs(150).unwrap();
/// assert_eq!(naturaldelta(d, &NaturalDeltaOptions::default()).unwrap(), "2 minutes");
/// ```
pub fn naturaldelta(value: TimeDelta, options: &NaturalDeltaOptions) -> Result<String, Error> {
    Locale::english().naturaldelta(value, options)
}

/// [`Locale::naturaltime`] in English.
///
/// A datetime without a UTC offset is UTC, not the time on the machine's clock as in Python,
/// unless the options say how far the local clock is ahead.
///
/// ```
/// use python_humanize_rs::{naturaltime, DateTime, NaturalTimeOptions};
/// let now = DateTime::new(2023, 11, 14, 22, 13, 20, 0).unwrap();
/// let then = DateTime::new(2023, 11, 14, 22, 8, 20, 0).unwrap();
/// let options = NaturalTimeOptions { when: Some(now), ..Default::default() };
/// assert_eq!(naturaltime(then, &options).unwrap(), "5 minutes ago");
/// assert_eq!(naturaltime(-30, &options).unwrap(), "30 seconds ago");
///
/// let now = now.with_offset(0).unwrap();
/// let in_new_york = DateTime::new(2023, 11, 14, 17, 8, 20, 0).unwrap();
/// let options = NaturalTimeOptions { when: Some(now), local_offset: -5 * 3600, ..Default::default() };
/// assert_eq!(naturaltime(in_new_york, &options).unwrap(), "5 minutes ago");
/// ```
pub fn naturaltime(
    value: impl Into<TimeValue>,
    options: &NaturalTimeOptions,
) -> Result<String, Error> {
    Locale::english().naturaltime(value, options)
}

/// [`Locale::naturalday`] in English.
///
/// "Today" is the date in UTC, not on the machine's clock as in Python, unless the value has a
/// UTC offset or the options say how far the local clock is ahead.
///
/// ```
/// use python_humanize_rs::{naturalday, Date, DateTime, NaturalDayOptions};
/// let now = DateTime::new(2023, 11, 14, 22, 13, 20, 0).unwrap();
/// let options = NaturalDayOptions { now: Some(now), ..Default::default() };
/// assert_eq!(naturalday(Date::new(2023, 11, 15).unwrap(), &options), "tomorrow");
/// assert_eq!(naturalday(Date::new(2023, 12, 25).unwrap(), &options), "Dec 25");
///
/// let now = now.with_offset(0).unwrap();
/// let istanbul = NaturalDayOptions { now: Some(now), local_offset: 3 * 3600, ..Default::default() };
/// assert_eq!(naturalday(Date::new(2023, 11, 15).unwrap(), &istanbul), "today");
/// ```
pub fn naturalday(value: impl Into<Day>, options: &NaturalDayOptions) -> String {
    Locale::english().naturalday(value, options)
}

/// [`Locale::naturaldate`] in English. "Today" is the date in UTC, as in [`naturalday`], unless
/// the value has a UTC offset or the options say how far the local clock is ahead.
///
/// ```
/// use python_humanize_rs::{naturaldate, Date, DateTime, NaturalDateOptions};
/// let now = DateTime::new(2023, 11, 14, 22, 13, 20, 0).unwrap();
/// let options = NaturalDateOptions { now: Some(now), ..Default::default() };
/// assert_eq!(naturaldate(Date::new(2023, 12, 25).unwrap(), &options), "Dec 25");
/// assert_eq!(naturaldate(Date::new(2021, 9, 5).unwrap(), &options), "Sep 05 2021");
/// ```
pub fn naturaldate(value: impl Into<Day>, options: &NaturalDateOptions) -> String {
    Locale::english().naturaldate(value, options)
}

/// [`Locale::precisedelta`] in English.
///
/// ```
/// use python_humanize_rs::{precisedelta, PreciseDeltaOptions, TimeDelta, Unit};
/// let d = TimeDelta::new(2, 3633, 123_000).unwrap();
/// assert_eq!(
///     precisedelta(d, &PreciseDeltaOptions::default()).unwrap(),
///     "2 days, 1 hour and 33.12 seconds"
/// );
/// let options = PreciseDeltaOptions { suppress: vec![Unit::Days], ..Default::default() };
/// assert_eq!(precisedelta(d, &options).unwrap(), "49 hours and 33.12 seconds");
/// ```
pub fn precisedelta(value: TimeDelta, options: &PreciseDeltaOptions) -> Result<String, Error> {
    Locale::english().precisedelta(value, options)
}

fn round_half_even(x: f64) -> f64 {
    x.round_ties_even()
}

impl Locale {
    /// A duration in words, rounded to the unit that makes sense ("2 minutes", "a year").
    /// Fails for a `minimum_unit` above seconds, as humanize does.
    ///
    /// ```
    /// use python_humanize_rs::{Locale, NaturalDeltaOptions, TimeDelta};
    /// let fr = Locale::new("fr_FR").unwrap();
    /// let d = TimeDelta::new(5, 0, 0).unwrap();
    /// assert_eq!(fr.naturaldelta(d, &NaturalDeltaOptions::default()).unwrap(), "5 jours");
    /// ```
    pub fn naturaldelta(
        &self,
        value: TimeDelta,
        options: &NaturalDeltaOptions,
    ) -> Result<String, Error> {
        let min_unit = options.minimum_unit;
        if min_unit > Unit::Seconds {
            return Err(Error::UnsupportedMinimumUnit(min_unit));
        }
        let int = |text: &str, n: i64| percent(text, &[Arg::Int(n.into())]);
        let delta = value.abs();
        let mut years = delta.days() / 365;
        let days = delta.days() % 365;
        let num_months = round_half_even(days as f64 / 30.5) as i64;
        let (seconds, micros) = (delta.seconds(), delta.microseconds());

        if years == 0 && days < 1 {
            if seconds == 0 {
                if min_unit == Unit::Microseconds && micros < 1000 {
                    let text = self.ngettext("%d microsecond", "%d microseconds", micros);
                    return int(text, micros);
                }
                if min_unit == Unit::Milliseconds
                    || (min_unit == Unit::Microseconds && (1000..1_000_000).contains(&micros))
                {
                    let ms = micros as f64 / 1000.0;
                    let text =
                        self.ngettext("%d millisecond", "%d milliseconds", ms.trunc() as i64);
                    return percent(text, &[Arg::Float(ms)]);
                }
                return Ok(self.gettext("a moment").into());
            }
            if seconds == 1 {
                return Ok(self.gettext("a second").into());
            }
            if seconds < 60 {
                return int(self.ngettext("%d second", "%d seconds", seconds), seconds);
            }
            if seconds < 3600 {
                let minutes = round_half_even(seconds as f64 / 60.0) as i64;
                return match minutes {
                    1 => Ok(self.gettext("a minute").into()),
                    60 => Ok(self.gettext("an hour").into()),
                    _ => int(self.ngettext("%d minute", "%d minutes", minutes), minutes),
                };
            }
            let hours = round_half_even(seconds as f64 / 3600.0) as i64;
            return match hours {
                1 => Ok(self.gettext("an hour").into()),
                24 => Ok(self.gettext("a day").into()),
                _ => int(self.ngettext("%d hour", "%d hours", hours), hours),
            };
        }
        if years == 0 {
            if days == 1 {
                return Ok(self.gettext("a day").into());
            }
            if !options.months || num_months == 0 {
                return int(self.ngettext("%d day", "%d days", days), days);
            }
            return match num_months {
                1 => Ok(self.gettext("a month").into()),
                12 => Ok(self.gettext("a year").into()),
                _ => int(
                    self.ngettext("%d month", "%d months", num_months),
                    num_months,
                ),
            };
        }
        if years == 1 {
            if num_months == 0 && days == 0 {
                return Ok(self.gettext("a year").into());
            }
            let one_year_days = || {
                int(
                    self.ngettext("1 year, %d day", "1 year, %d days", days),
                    days,
                )
            };
            if num_months == 0 || !options.months {
                return one_year_days();
            }
            return match num_months {
                1 => Ok(self.gettext("1 year, 1 month").into()),
                12 => {
                    years += 1;
                    int(self.ngettext("%d year", "%d years", years), years)
                }
                _ => int(
                    self.ngettext("1 year, %d month", "1 year, %d months", num_months),
                    num_months,
                ),
            };
        }
        let years = round_half_even(delta.days() as f64 / 365.0) as i64;
        let text = self
            .ngettext("%d year", "%d years", years)
            .replace("%d", "%s");
        percent(&text, &[Arg::Str(&self.intcomma(years, None))])
    }

    /// A point in time in words relative to now ("5 minutes ago", "a day from now", "now").
    /// Fails as humanize does for a `minimum_unit` above seconds and for times outside years 1
    /// to 9999.
    ///
    /// A datetime without a UTC offset is UTC, not the time on the machine's clock as in
    /// Python, unless [`NaturalTimeOptions::local_offset`] is set.
    ///
    /// ```
    /// use python_humanize_rs::{DateTime, Locale, NaturalTimeOptions, TimeDelta};
    /// let de = Locale::new("de_DE").unwrap();
    /// let now = DateTime::new(2023, 11, 14, 22, 13, 20, 0).unwrap();
    /// let options = NaturalTimeOptions { when: Some(now), ..Default::default() };
    /// let d = TimeDelta::from_secs(-7200).unwrap();
    /// assert_eq!(de.naturaltime(d, &options).unwrap(), "2 Stunden ab jetzt");
    /// ```
    pub fn naturaltime(
        &self,
        value: impl Into<TimeValue>,
        options: &NaturalTimeOptions,
    ) -> Result<String, Error> {
        let local = options.local_offset;
        let value = match value.into() {
            TimeValue::DateTime(v) => TimeValue::DateTime(v.to_naive_local(local)?),
            other => other,
        };
        let now = match options.when {
            Some(when) => when,
            None => DateTime::now_utc().with_offset(0)?,
        }
        .to_naive_local(local)?;
        let (delta, future) = match value {
            TimeValue::DateTime(v) => (now - v, v > now),
            TimeValue::TimeDelta(d) => (d, now.checked_sub(d)? > now),
            TimeValue::Seconds(x) => {
                if x.is_nan() {
                    return Ok("nan".into());
                }
                let d = TimeDelta::from_secs_f64(round_half_even(x))?;
                now.checked_sub(d)?;
                (d, options.future)
            }
        };
        let ago = if future {
            self.gettext("%s from now")
        } else {
            self.gettext("%s ago")
        };
        let delta_options = NaturalDeltaOptions {
            months: options.months,
            minimum_unit: options.minimum_unit,
        };
        let text = self.naturaldelta(delta.abs(), &delta_options)?;
        if text == self.gettext("a moment") {
            return Ok(self.gettext("now").into());
        }
        percent(ago, &[Arg::Str(&text)])
    }

    /// "today", "tomorrow" or "yesterday", or else the date in `format`.
    ///
    /// "Today" is the date in UTC, not on the machine's clock as in Python, unless the value has
    /// a UTC offset or [`NaturalDayOptions::local_offset`] is set.
    ///
    /// ```
    /// use python_humanize_rs::{Date, DateTime, Locale, NaturalDayOptions};
    /// let es = Locale::new("es_ES").unwrap();
    /// let now = DateTime::new(2023, 11, 14, 22, 13, 20, 0).unwrap();
    /// let options = NaturalDayOptions { now: Some(now), ..Default::default() };
    /// assert_eq!(es.naturalday(Date::new(2023, 11, 13).unwrap(), &options), "ayer");
    /// ```
    pub fn naturalday(&self, value: impl Into<Day>, options: &NaturalDayOptions) -> String {
        let value = value.into();
        let Some((date, today)) = date_and_today(value, options.now, options.local_offset) else {
            return day_text(value);
        };
        match date.to_ordinal() - today {
            0 => self.gettext("today").into(),
            1 => self.gettext("tomorrow").into(),
            -1 => self.gettext("yesterday").into(),
            _ => DateTime::from_date(date).strftime_on(options.local_offset, &options.format),
        }
    }

    /// Like [`Locale::naturalday`], adding the year for dates about five months or more away.
    ///
    /// "Today" is the date in UTC, not on the machine's clock as in Python, unless the value has
    /// a UTC offset or [`NaturalDateOptions::local_offset`] is set.
    ///
    /// ```
    /// use python_humanize_rs::{Date, DateTime, Locale, NaturalDateOptions};
    /// let now = DateTime::new(2023, 11, 14, 22, 13, 20, 0).unwrap();
    /// let options = NaturalDateOptions { now: Some(now), ..Default::default() };
    /// let en = Locale::english();
    /// assert_eq!(en.naturaldate(Date::new(2024, 6, 1).unwrap(), &options), "Jun 01 2024");
    /// ```
    pub fn naturaldate(&self, value: impl Into<Day>, options: &NaturalDateOptions) -> String {
        let value = value.into();
        let Some((date, today)) = date_and_today(value, options.now, options.local_offset) else {
            return day_text(value);
        };
        let far = (date.to_ordinal() - today).abs() as f64 >= 5.0 * 365.0 / 12.0;
        let day_options = NaturalDayOptions {
            format: if far { "%b %d %Y" } else { "%b %d" }.into(),
            now: options.now,
            local_offset: options.local_offset,
        };
        self.naturalday(value, &day_options)
    }

    /// A duration with every unit down to `minimum_unit` ("1 hour, 2 minutes and 3.50
    /// seconds"), the smallest one fractional in `format`.
    ///
    /// Fails as humanize does: when `minimum_unit` and every unit above it are suppressed, when
    /// `format` cannot format a float or does not give a number, and when `now - value` leaves
    /// years 1 to 9999.
    ///
    /// ```
    /// use python_humanize_rs::{Locale, PreciseDeltaOptions, TimeDelta, Unit};
    /// let d = TimeDelta::new(0, 90, 100).unwrap();
    /// let options = PreciseDeltaOptions {
    ///     suppress: vec![Unit::Seconds, Unit::Milliseconds, Unit::Microseconds],
    ///     ..Default::default()
    /// };
    /// assert_eq!(Locale::english().precisedelta(d, &options).unwrap(), "1.50 minutes");
    /// ```
    pub fn precisedelta(
        &self,
        value: TimeDelta,
        options: &PreciseDeltaOptions,
    ) -> Result<String, Error> {
        let now = match options.now {
            Some(now) => now.to_naive_utc()?,
            None => DateTime::now_utc(),
        };
        now.checked_sub(value)?;
        let delta = value.abs();
        let format = options.format.as_str();

        let mut min_unit = options.minimum_unit;
        if options.suppress.contains(&min_unit) {
            min_unit = Unit::ALL
                .into_iter()
                .find(|u| *u > min_unit && !options.suppress.contains(u))
                .ok_or(Error::MinimumUnitSuppressed)?;
        }
        let suppressed = |u: Unit| u < min_unit || options.suppress.contains(&u);
        let split = |value: Num, divisor: Num, unit: Unit| -> Result<(Num, Num), Error> {
            if unit == min_unit {
                return Ok((rounding_by_fmt(format, value.div(divisor))?, Num::Int(0)));
            }
            if suppressed(unit) {
                return Ok((Num::Int(0), value));
            }
            let (q, r) = value.divmod(divisor);
            Ok((q, Num::Int(r.trunc())))
        };

        let (mut years, days) = split(Num::Int(delta.days()), Num::Int(365), Unit::Years)?;
        let (mut months, days) = split(days, Num::Float(30.5), Unit::Months)?;
        let secs = days.mul(Num::Int(24 * 3600)).add(Num::Int(delta.seconds()));
        let (mut days, secs) = split(secs, Num::Int(24 * 3600), Unit::Days)?;
        let (mut hours, secs) = split(secs, Num::Int(3600), Unit::Hours)?;
        let (mut minutes, secs) = split(secs, Num::Int(60), Unit::Minutes)?;
        let usecs = secs
            .mul(Num::Float(1e6))
            .add(Num::Int(delta.microseconds()));
        let (mut secs, usecs) = split(usecs, Num::Float(1e6), Unit::Seconds)?;
        let (mut msecs, usecs) = split(usecs, Num::Int(1000), Unit::Milliseconds)?;

        let one = Num::Int(1);
        if msecs.ge(1000.0) && !suppressed(Unit::Seconds) {
            msecs = msecs.sub(Num::Int(1000));
            secs = secs.add(one);
        }
        if secs.ge(60.0) && !suppressed(Unit::Minutes) {
            secs = secs.sub(Num::Int(60));
            minutes = minutes.add(one);
        }
        if minutes.ge(60.0) && !suppressed(Unit::Hours) {
            minutes = minutes.sub(Num::Int(60));
            hours = hours.add(one);
        }
        if hours.ge(24.0) && !suppressed(Unit::Days) {
            hours = hours.sub(Num::Int(24));
            days = days.add(one);
        }
        if days.ge(31.0) && !suppressed(Unit::Months) {
            days = days.sub(Num::Int(31));
            months = months.add(one);
        }
        if months.ge(12.0) && !suppressed(Unit::Years) {
            months = months.sub(Num::Int(12));
            years = years.add(one);
        }

        let amounts = [
            (Unit::Years, "%d year", "%d years", years),
            (Unit::Months, "%d month", "%d months", months),
            (Unit::Days, "%d day", "%d days", days),
            (Unit::Hours, "%d hour", "%d hours", hours),
            (Unit::Minutes, "%d minute", "%d minutes", minutes),
            (Unit::Seconds, "%d second", "%d seconds", secs),
            (
                Unit::Milliseconds,
                "%d millisecond",
                "%d milliseconds",
                msecs,
            ),
            (
                Unit::Microseconds,
                "%d microsecond",
                "%d microseconds",
                usecs,
            ),
        ];
        let mut texts: Vec<String> = Vec::new();
        for (unit, singular, plural, amount) in amounts {
            if amount.f() > 0.0 || (texts.is_empty() && unit == min_unit) {
                check_finite(amount.f())?;
                let n = if 1.0 < amount.f() && amount.f() < 2.0 {
                    2
                } else {
                    amount.trunc()
                };
                let text = self.ngettext(singular, plural, n);
                if unit == min_unit && amount.fract() > 0.0 {
                    texts.push(percent(&text.replace("%d", format), &[amount.arg()])?);
                } else if unit == Unit::Years {
                    let amount = if amount.fract() == 0.0 {
                        Num::Int(amount.trunc())
                    } else {
                        amount
                    };
                    let number = match amount {
                        Num::Int(i) => self.intcomma(i, None),
                        Num::Float(x) => self.intcomma(x, None),
                    };
                    texts.push(percent(&text.replace("%d", "%s"), &[Arg::Str(&number)])?);
                    // humanize's `continue` here skips the stop at the minimum unit.
                    continue;
                } else {
                    texts.push(percent(text, &[amount.arg()])?);
                }
            }
            if unit == min_unit {
                break;
            }
        }
        match texts.as_slice() {
            [only] => Ok(only.clone()),
            [head @ .., tail] => percent(
                self.gettext("%s and %s"),
                &[Arg::Str(&head.join(", ")), Arg::Str(tail)],
            ),
            [] => Ok(String::new()),
        }
    }
}

/// The value's date and today's ordinal, as humanize computes them: today in the value's own UTC
/// offset when it has one, else on the local clock, `local` seconds ahead of UTC. `None` when
/// today falls outside years 1 to 9999.
fn date_and_today(value: Day, now: Option<DateTime>, local: i32) -> Option<(Date, i64)> {
    let now = match now {
        Some(now) => now,
        None => DateTime::now_utc().with_offset(0).ok()?,
    };
    let (date, offset) = match value {
        Day::Date(d) => (d, None),
        Day::DateTime(t) => (t.date(), t.offset()),
    };
    let today = now.date_at_offset(offset.unwrap_or(local), local)?;
    Some((date, today.to_ordinal()))
}

fn day_text(value: Day) -> String {
    match value {
        Day::Date(d) => d.to_string(),
        Day::DateTime(t) => t.to_string(),
    }
}

/// `_rounding_by_fmt`: `format % value`, read back as an `int` when Python's `int()` accepts it,
/// else as a `float`.
fn rounding_by_fmt(format: &str, value: f64) -> Result<Num, Error> {
    let text = percent(format, &[Arg::Float(value)])?;
    match py_int(&text) {
        Some(i) => Ok(Num::Int(i)),
        None => parse_float(&text).map(Num::Float),
    }
}

/// Python's `int(text)`, `None` where it raises `ValueError` (or past `i64`).
fn py_int(text: &str) -> Option<i64> {
    let text = number_text(text)?;
    let digits = text.strip_prefix(['+', '-']).unwrap_or(&text);
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// A Python number in `precisedelta`'s arithmetic: an `int` stays an `int` until a `float`
/// joins it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Num {
    Int(i64),
    Float(f64),
}

impl Num {
    fn f(self) -> f64 {
        match self {
            Num::Int(i) => i as f64,
            Num::Float(x) => x,
        }
    }

    fn both(self, other: Num, int: fn(i64, i64) -> i64, float: fn(f64, f64) -> f64) -> Num {
        match (self, other) {
            (Num::Int(a), Num::Int(b)) => Num::Int(int(a, b)),
            (a, b) => Num::Float(float(a.f(), b.f())),
        }
    }

    fn add(self, other: Num) -> Num {
        self.both(other, i64::saturating_add, |a, b| a + b)
    }

    fn sub(self, other: Num) -> Num {
        self.both(other, i64::saturating_sub, |a, b| a - b)
    }

    fn mul(self, other: Num) -> Num {
        self.both(other, i64::saturating_mul, |a, b| a * b)
    }

    fn div(self, other: Num) -> f64 {
        self.f() / other.f()
    }

    fn ge(self, x: f64) -> bool {
        self.f() >= x
    }

    /// `divmod(self, other)`, with Python's float rules when either is a float.
    fn divmod(self, other: Num) -> (Num, Num) {
        match (self, other) {
            (Num::Int(a), Num::Int(b)) => (Num::Int(a.div_euclid(b)), Num::Int(a.rem_euclid(b))),
            (a, b) => {
                let (x, y) = (a.f(), b.f());
                let mut m = x % y;
                let mut div = (x - m) / y;
                if m != 0.0 {
                    if (y < 0.0) != (m < 0.0) {
                        m += y;
                        div -= 1.0;
                    }
                } else {
                    m = 0.0f64.copysign(y);
                }
                let q = if div != 0.0 {
                    let fl = div.floor();
                    if div - fl > 0.5 { fl + 1.0 } else { fl }
                } else {
                    0.0f64.copysign(x / y)
                };
                (Num::Float(q), Num::Float(m))
            }
        }
    }

    /// `int(self)`.
    fn trunc(self) -> i64 {
        match self {
            Num::Int(i) => i,
            Num::Float(x) => x.trunc() as i64,
        }
    }

    /// `math.modf(self)[0]`.
    fn fract(self) -> f64 {
        match self {
            Num::Int(_) => 0.0,
            Num::Float(x) => x.fract(),
        }
    }

    fn arg(self) -> Arg<'static> {
        match self {
            Num::Int(i) => Arg::Int(i.into()),
            Num::Float(x) => Arg::Float(x),
        }
    }
}
