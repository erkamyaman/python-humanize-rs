use crate::*;
use python_humanize_rs::{DateTime, NaturalTimeOptions, TimeDelta, TimeValue, Unit};

/// Python's truth value of an argument.
pub(super) fn truthy(v: &Py) -> bool {
    match v {
        Py::None => false,
        Py::Bool(b) => *b,
        Py::Int(s) => !s.trim_start_matches('-').trim_start_matches('0').is_empty(),
        Py::Float(x) => *x != 0.0,
        Py::Str(s) => !s.is_empty(),
        Py::List(items) | Py::Tuple(items) | Py::Set(items) => !items.is_empty(),
        Py::Dict(pairs) => !pairs.is_empty(),
        Py::TimeDelta(d, s, us) => (*d, *s, *us) != (0, 0, 0),
        _ => true,
    }
}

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
        Py::Decimal(s) => match s.trim_start_matches('-') {
            "NaN" | "sNaN" => return Ok(None),
            "Infinity" => return Err(raise("OverflowError", "cannot round an infinity")),
            _ => s.parse().unwrap_or(0.0),
        },
        Py::Fraction(n, d) => int_as_f64(n) / int_as_f64(d),
        _ => return Ok(None),
    }))
}

/// `naturaltime`.
pub fn naturaltime(
    locale: Value,
    now: Value,
    value: Value,
    future: Option<Value>,
    months: Option<Value>,
    minimum_unit: Option<Value>,
    when: Option<Value>,
) -> Result<Value, String> {
    let locale = locale_arg(&locale)?;
    let now = now_arg(&now)?;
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
        ..Default::default()
    };
    let minimum_unit = match opt(&minimum_unit).map(|u| unit_arg(&u)).transpose() {
        Ok(unit) => unit.unwrap_or(Unit::Seconds),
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
        .map_err(lib_err)
}
