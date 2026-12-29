use crate::pynum::{py_number, truthy};
use crate::*;
use python_humanize_rs::{
    ClampOptions, DateTime, Error, NaturalTimeOptions, TimeDelta, TimeValue, Unit,
};

/// A recorded `datetime` argument.
pub(super) fn datetime_arg(iso: &str) -> Result<DateTime, String> {
    iso.parse().map_err(lib_err)
}

/// A recorded `timedelta` argument.
pub(super) fn timedelta_arg(days: i64, seconds: i64, micros: i64) -> Result<TimeDelta, String> {
    TimeDelta::new(days, seconds, micros).map_err(lib_err)
}

/// The adapter's `now`: a naive datetime.
pub(super) fn now_arg(v: &Value) -> Result<DateTime, String> {
    match Py::from_json(v) {
        Py::DateTime(iso) => {
            let now = datetime_arg(&iso)?;
            if now.offset().is_none() {
                return Ok(now);
            }
            Err(raise("TypeError", "now must be a naive datetime"))
        }
        _ => Err(raise("TypeError", "now must be a naive datetime")),
    }
}

/// A unit name, read as `Unit[name.upper()]`.
pub(super) fn unit_arg(v: &Py) -> Result<Unit, String> {
    match v {
        Py::Str(s) => s.parse().map_err(lib_err),
        other => Err(raise(
            "AttributeError",
            format!("'{}' object has no attribute 'upper'", other.type_name()),
        )),
    }
}

pub(super) fn unit_err(e: Error, unit: &Option<Py>) -> String {
    match (&e, unit) {
        (Error::UnsupportedMinimumUnit(_), Some(unit)) => raise(
            "ValueError",
            format!("Minimum unit '{}' not supported", py_str(unit)),
        ),
        _ => lib_err(e),
    }
}

pub(super) fn offset_arg(v: &Option<Value>) -> Result<i32, String> {
    let seconds = match opt(v) {
        None => Some(0),
        Some(Py::Int(s)) => s.parse().ok(),
        Some(_) => None,
    };
    seconds
        .filter(|s: &i32| s.unsigned_abs() < 86_400)
        .ok_or_else(|| {
            raise(
                "TypeError",
                "local_offset must be a whole number of seconds, less than a day",
            )
        })
}

/// An `int` argument as a float, the nearest finite one for an int too large for `f64`.
pub(super) fn int_as_f64(digits: &str) -> f64 {
    let x: f64 = digits.parse().unwrap_or(0.0);
    if x.is_infinite() {
        f64::MAX.copysign(x)
    } else {
        x
    }
}

/// `round(value)` for a number, `None` where it raises `ValueError` or `TypeError`.
fn rounded_seconds(value: &Py) -> Result<Option<f64>, String> {
    Ok(Some(match value {
        Py::Bool(b) => f64::from(u8::from(*b)),
        Py::Int(s) => int_as_f64(s),
        Py::Float(x) if x.is_nan() => return Ok(None),
        Py::Float(x) => *x,
        Py::Decimal(s) if s.ends_with("NaN") => return Ok(None),
        Py::Decimal(s) if s.ends_with("Infinity") => {
            return Err(raise("OverflowError", "cannot convert Infinity to integer"));
        }
        Py::Decimal(_) | Py::Fraction(..) => exactly_rounded(value),
        _ => return Ok(None),
    }))
}

fn exactly_rounded(value: &Py) -> f64 {
    let Some(n) = py_number(value) else {
        return 0.0;
    };
    let x = n.to_f64();
    if x.is_infinite() {
        return f64::MAX.copysign(x);
    }
    let whole = ClampOptions {
        format: "{:.0f}".into(),
        ..Default::default()
    };
    python_humanize_rs::clamp(n, &whole).map_or(x, |text| int_as_f64(&text))
}

/// `naturaltime`.
#[allow(clippy::too_many_arguments)]
pub fn naturaltime(
    locale: Value,
    now: Value,
    value: Value,
    future: Option<Value>,
    months: Option<Value>,
    minimum_unit: Option<Value>,
    when: Option<Value>,
    local_offset: Option<Value>,
) -> Result<Value, String> {
    let locale = locale_arg(&locale)?;
    let now = now_arg(&now)?;
    let local_offset = offset_arg(&local_offset)?;
    let value = Py::from_json(&value);
    let time_value = match &value {
        Py::DateTime(iso) => TimeValue::DateTime(datetime_arg(iso)?),
        Py::TimeDelta(d, s, us) => TimeValue::TimeDelta(timedelta_arg(*d, *s, *us)?),
        other => match rounded_seconds(other)? {
            Some(x) => TimeValue::Seconds(x),
            None => return Ok(string(py_str(other))),
        },
    };
    let when = match opt(&when) {
        Some(Py::DateTime(iso)) => datetime_arg(&iso)?,
        Some(Py::Date(iso)) if !matches!(time_value, TimeValue::DateTime(_)) => datetime_arg(&iso)?,
        Some(w) if truthy(&w) => {
            let operand = match time_value {
                TimeValue::DateTime(_) => "datetime",
                TimeValue::TimeDelta(_) => "datetime.timedelta",
                TimeValue::Seconds(_) => return Ok(string(py_str(&value))),
            };
            return Err(raise(
                "TypeError",
                format!(
                    "unsupported operand type(s) for -: '{}' and '{operand}'",
                    w.type_name()
                ),
            ));
        }
        _ => now,
    };
    let defaults = NaturalTimeOptions {
        future: opt(&future).is_some_and(|f| truthy(&f)),
        months: opt(&months).is_none_or(|m| truthy(&m)),
        when: Some(when),
        local_offset,
        ..Default::default()
    };
    let unit = opt(&minimum_unit);
    let minimum_unit = match unit.as_ref().map_or(Ok(Unit::Seconds), unit_arg) {
        Ok(unit) => unit,
        Err(e) => {
            // humanize reads `minimum_unit` only once the value has a date.
            locale.naturaltime(time_value, &defaults).map_err(lib_err)?;
            return Err(e);
        }
    };
    let options = NaturalTimeOptions {
        minimum_unit,
        ..defaults
    };
    locale
        .naturaltime(time_value, &options)
        .map(string)
        .map_err(|e| unit_err(e, &unit))
}
