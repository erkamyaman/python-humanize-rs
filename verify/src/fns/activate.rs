use crate::*;

/// `activate`: `True`, or what `humanize.activate` raises.
pub fn activate(locale: Value) -> Result<Value, String> {
    locale_arg(&locale).map(|_| Value::Bool(true))
}
