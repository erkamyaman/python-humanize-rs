use super::naturalday::day_arg;
use super::naturaltime::now_arg;
use crate::*;
use python_humanize_rs::NaturalDateOptions;

/// `naturaldate`.
pub fn naturaldate(locale: Value, now: Value, value: Value) -> Result<Value, String> {
    let locale = locale_arg(&locale)?;
    let now = now_arg(&now)?;
    let value = Py::from_json(&value);
    let Some(day) = day_arg(&value)? else {
        return Ok(string(py_str(&value)));
    };
    Ok(string(
        locale.naturaldate(day, &NaturalDateOptions { now: Some(now) }),
    ))
}
