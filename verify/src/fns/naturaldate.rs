use super::naturalday::day_arg;
use super::naturaltime::{now_arg, offset_arg};
use crate::*;
use python_humanize_rs::NaturalDateOptions;

/// `naturaldate`.
pub fn naturaldate(
    locale: Value,
    now: Value,
    value: Value,
    local_offset: Option<Value>,
) -> Result<Value, String> {
    let locale = locale_arg(&locale)?;
    let options = NaturalDateOptions {
        now: Some(now_arg(&now)?),
        local_offset: offset_arg(&local_offset)?,
    };
    let value = Py::from_json(&value);
    let Some(day) = day_arg(&value)? else {
        return Ok(string(py_str(&value)));
    };
    Ok(string(locale.naturaldate(day, &options)))
}
