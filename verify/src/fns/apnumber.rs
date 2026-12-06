use crate::pynum::float_then_int;
use crate::*;

/// `apnumber`.
pub fn apnumber(locale: Value, value: Value) -> Result<Value, String> {
    let locale = locale_arg(&locale)?;
    Ok(string(match float_then_int(&Py::from_json(&value))? {
        Ok(n) => locale.apnumber(n),
        Err(text) => text,
    }))
}
