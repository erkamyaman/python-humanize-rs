use super::naturaltime::{timedelta_arg, truthy, unit_arg};
use crate::*;
use python_humanize_rs::{NaturalDeltaOptions, TimeDelta, Unit};

/// Python's `int(text)` succeeds.
fn int_parses(text: &str) -> bool {
    let t = text.trim();
    let t = t.strip_prefix(['+', '-']).unwrap_or(t);
    let b = t.as_bytes();
    !b.is_empty()
        && b.first().is_some_and(u8::is_ascii_digit)
        && b.last().is_some_and(u8::is_ascii_digit)
        && b.iter().all(|c| c.is_ascii_digit() || *c == b'_')
        && !t.contains("__")
}

/// `int(value)` then `float(value)`: the seconds, `None` where humanize returns `str(value)`.
fn seconds(value: &Py) -> Result<Option<f64>, String> {
    Ok(Some(match value {
        Py::Bool(b) => f64::from(u8::from(*b)),
        Py::Int(s) => {
            let x: f64 = s.parse().unwrap_or(0.0);
            if x.is_infinite() {
                return Err(raise("OverflowError", "int too large to convert to float"));
            }
            x
        }
        Py::Float(x) if !x.is_finite() => return Ok(None),
        Py::Float(x) => *x,
        Py::Str(s) if int_parses(s) => s.trim().replace('_', "").parse().unwrap_or(0.0),
        Py::Decimal(s) => match s.parse::<f64>() {
            Ok(x) if x.is_finite() => x,
            _ => return Ok(None),
        },
        Py::Fraction(n, d) => n.parse::<f64>().unwrap_or(0.0) / d.parse::<f64>().unwrap_or(1.0),
        _ => return Ok(None),
    }))
}

/// `naturaldelta`.
pub fn naturaldelta(
    locale: Value,
    value: Value,
    months: Option<Value>,
    minimum_unit: Option<Value>,
) -> Result<Value, String> {
    let locale = locale_arg(&locale)?;
    let minimum_unit = match opt(&minimum_unit) {
        Some(u) => unit_arg(&u)?,
        None => Unit::Seconds,
    };
    let options = NaturalDeltaOptions {
        months: opt(&months).is_none_or(|m| truthy(&m)),
        minimum_unit,
    };
    // humanize checks `minimum_unit` before it reads the value.
    locale
        .naturaldelta(TimeDelta::ZERO, &options)
        .map_err(lib_err)?;
    let value = Py::from_json(&value);
    let delta = match &value {
        Py::TimeDelta(d, s, us) => timedelta_arg(*d, *s, *us)?,
        other => match seconds(other)? {
            Some(x) => TimeDelta::from_secs_f64(x).map_err(lib_err)?,
            None => return Ok(string(py_str(other))),
        },
    };
    locale
        .naturaldelta(delta, &options)
        .map(string)
        .map_err(lib_err)
}
