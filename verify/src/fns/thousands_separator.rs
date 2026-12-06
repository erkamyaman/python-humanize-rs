use crate::*;

/// `thousands_separator`.
pub fn thousands_separator(locale: Value) -> Result<Value, String> {
    Ok(string(locale_arg(&locale)?.thousands_separator()))
}
