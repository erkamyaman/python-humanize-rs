use crate::pynum::{caught, py_float};
use crate::*;

/// `fractional`.
pub fn fractional(value: Value) -> Result<Value, String> {
    let value = Py::from_json(&value);
    match py_float(&value) {
        Ok(x) => Ok(string(python_humanize_rs::fractional(x))),
        Err(e) if caught(&e) => Ok(string(py_str(&value))),
        Err(e) => Err(e),
    }
}
