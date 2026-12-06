use super::naturaltime::{datetime_arg, int_as_f64, now_arg, timedelta_arg, unit_arg};
use crate::*;
use python_humanize_rs::{PreciseDeltaOptions, TimeDelta, Unit};

/// `timedelta(seconds=value)` (or `now - value` for a datetime), `None` where humanize returns
/// `str(value)`.
fn delta_arg(value: &Py, now: python_humanize_rs::DateTime) -> Result<Option<TimeDelta>, String> {
    let delta = match value {
        Py::TimeDelta(d, s, us) => return timedelta_arg(*d, *s, *us).map(Some),
        Py::DateTime(iso) => {
            let t = datetime_arg(iso)?;
            if t.offset().is_some() {
                return Err(raise(
                    "TypeError",
                    "can't subtract offset-naive and offset-aware datetimes",
                ));
            }
            return Ok(Some(now - t));
        }
        Py::Bool(b) => TimeDelta::from_secs(i64::from(*b)),
        Py::Int(s) => match s.parse::<i64>() {
            Ok(i) => TimeDelta::from_secs(i),
            Err(_) => TimeDelta::from_secs_f64(int_as_f64(s)),
        },
        Py::Float(x) if x.is_nan() => return Ok(None),
        Py::Float(x) => TimeDelta::from_secs_f64(*x),
        _ => return Ok(None),
    };
    delta.map(Some).map_err(lib_err)
}

/// `{Unit[s.upper()] for s in suppress}`.
fn suppress_arg(v: &Py) -> Result<Vec<Unit>, String> {
    let names: Vec<Py> = match v {
        Py::Str(s) => s.chars().map(|c| Py::Str(c.to_string())).collect(),
        Py::List(items) | Py::Tuple(items) | Py::Set(items) => items.clone(),
        Py::Dict(pairs) => pairs.iter().map(|(k, _)| k.clone()).collect(),
        other => {
            return Err(raise(
                "TypeError",
                format!("'{}' object is not iterable", other.type_name()),
            ));
        }
    };
    names.iter().map(unit_arg).collect()
}

/// `precisedelta`.
pub fn precisedelta(
    locale: Value,
    now: Value,
    value: Value,
    minimum_unit: Option<Value>,
    suppress: Option<Value>,
    format: Option<Value>,
) -> Result<Value, String> {
    let locale = locale_arg(&locale)?;
    let now = now_arg(&now)?;
    let value = Py::from_json(&value);
    let Some(delta) = delta_arg(&value, now)? else {
        return Ok(string(py_str(&value)));
    };
    let defaults = PreciseDeltaOptions {
        now: Some(now),
        ..Default::default()
    };
    let units = (|| {
        let suppress = opt(&suppress).map(|s| suppress_arg(&s)).transpose()?;
        let minimum_unit = opt(&minimum_unit).map(|u| unit_arg(&u)).transpose()?;
        Ok::<_, String>((
            suppress.unwrap_or_default(),
            minimum_unit.unwrap_or(Unit::Seconds),
        ))
    })();
    let (suppress, minimum_unit) = match units {
        Ok(units) => units,
        Err(e) => {
            // humanize reads the units only once the value has a date.
            locale.precisedelta(delta, &defaults).map_err(lib_err)?;
            return Err(e);
        }
    };
    let format = match opt(&format) {
        Some(Py::Str(s)) => s,
        Some(other) => {
            return Err(raise(
                "TypeError",
                format!(
                    "unsupported operand type(s) for %: '{}' and 'float'",
                    other.type_name()
                ),
            ));
        }
        None => defaults.format.clone(),
    };
    let options = PreciseDeltaOptions {
        minimum_unit,
        suppress,
        format,
        ..defaults
    };
    locale
        .precisedelta(delta, &options)
        .map(string)
        .map_err(lib_err)
}
