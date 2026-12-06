use super::naturaltime::{datetime_arg, now_arg};
use crate::*;
use python_humanize_rs::{Date, Day, NaturalDayOptions};

/// One argument of `date(year, month, day)` as a C int, `None` past its range.
fn c_int(v: &Py) -> Result<Option<i64>, String> {
    match v {
        Py::Bool(b) => Ok(Some(i64::from(*b))),
        Py::Int(s) => Ok(s.parse::<i32>().ok().map(i64::from)),
        other => Err(raise(
            "TypeError",
            format!(
                "'{}' object cannot be interpreted as an integer",
                other.type_name()
            ),
        )),
    }
}

/// `date(value.year, value.month, value.day)`: the day, `None` where humanize returns
/// `str(value)`.
pub(super) fn day_arg(value: &Py) -> Result<Option<Day>, String> {
    match value {
        Py::Date(iso) => Ok(Some(Day::Date(iso.parse().map_err(lib_err)?))),
        Py::DateTime(iso) => Ok(Some(Day::DateTime(datetime_arg(iso)?))),
        Py::Object(_, attrs) => {
            let attr = |name: &str| attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v);
            let (Some(y), Some(m), Some(d)) = (attr("year"), attr("month"), attr("day")) else {
                return Ok(None);
            };
            let mut fields = [0i64; 3];
            for (field, v) in fields.iter_mut().zip([y, m, d]) {
                match c_int(v)? {
                    Some(n) => *field = n,
                    None => return Ok(None),
                }
            }
            let [y, m, d] = fields;
            let (Ok(m), Ok(d)) = (u32::try_from(m), u32::try_from(d)) else {
                return Ok(None);
            };
            Ok(Date::new(y as i32, m, d).ok().map(Day::Date))
        }
        _ => Ok(None),
    }
}

/// `naturalday`.
pub fn naturalday(
    locale: Value,
    now: Value,
    value: Value,
    format: Option<Value>,
) -> Result<Value, String> {
    let locale = locale_arg(&locale)?;
    let now = now_arg(&now)?;
    let value = Py::from_json(&value);
    let Some(day) = day_arg(&value)? else {
        return Ok(string(py_str(&value)));
    };
    let format = match opt(&format) {
        Some(Py::Str(s)) => s,
        Some(other) => {
            return Err(raise(
                "TypeError",
                format!(
                    "strftime() argument 1 must be str, not {}",
                    other.type_name()
                ),
            ));
        }
        None => NaturalDayOptions::default().format,
    };
    let options = NaturalDayOptions {
        format,
        now: Some(now),
    };
    Ok(string(locale.naturalday(day, &options)))
}
