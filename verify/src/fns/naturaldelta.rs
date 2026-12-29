use super::naturaltime::{timedelta_arg, unit_arg, unit_err};
use crate::pynum::{caught, py_float, py_int, truthy};
use crate::*;
use python_humanize_rs::{NaturalDeltaOptions, TimeDelta, Unit};

/// `int(value)` then `float(value)`: the seconds, or the text humanize returns.
fn seconds(value: &Py) -> Result<Result<f64, String>, String> {
    if py_int(value).is_err() {
        return Ok(Err(py_str(value)));
    }
    match py_float(value) {
        Ok(x) if x.is_infinite() => Ok(Err(float_repr(x))),
        Err(e) if caught(&e) => Ok(Err(py_str(value))),
        x => x.map(Ok),
    }
}

/// `naturaldelta`.
pub fn naturaldelta(
    locale: Value,
    value: Value,
    months: Option<Value>,
    minimum_unit: Option<Value>,
) -> Result<Value, String> {
    let locale = locale_arg(&locale)?;
    let unit = opt(&minimum_unit);
    let options = NaturalDeltaOptions {
        months: opt(&months).is_none_or(|m| truthy(&m)),
        minimum_unit: unit.as_ref().map_or(Ok(Unit::Seconds), unit_arg)?,
    };
    // humanize checks `minimum_unit` before it reads the value.
    locale
        .naturaldelta(TimeDelta::ZERO, &options)
        .map_err(|e| unit_err(e, &unit))?;
    let value = Py::from_json(&value);
    let delta = match &value {
        Py::TimeDelta(d, s, us) => timedelta_arg(*d, *s, *us)?,
        other => match seconds(other)? {
            Ok(x) => TimeDelta::from_secs_f64(x).map_err(lib_err)?,
            Err(text) => return Ok(string(text)),
        },
    };
    locale
        .naturaldelta(delta, &options)
        .map(string)
        .map_err(lib_err)
}
