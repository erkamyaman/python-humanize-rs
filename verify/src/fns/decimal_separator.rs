use crate::*;

/// `decimal_separator`.
pub fn decimal_separator(locale: Value) -> Result<Value, String> {
    Ok(string(locale_arg(&locale)?.decimal_separator()))
}
