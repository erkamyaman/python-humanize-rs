use crate::pynum::{caught, py_float, py_int};
use crate::*;
use python_humanize_rs::{Number, ScientificOptions};

/// `scientific`.
pub fn scientific(value: Value, precision: Option<Value>) -> Result<Value, String> {
    let value = Py::from_json(&value);
    let x = match py_float(&value) {
        Ok(x) => x,
        Err(e) if caught(&e) => return Ok(string(py_str(&value))),
        Err(e) => return Err(e),
    };
    let mut options = ScientificOptions::default();
    if let Some(p) = opt(&precision).filter(|_| x.is_finite()) {
        let p = py_int(&p)?;
        if p < Number::from(0) {
            return Err(raise("ValueError", "Format specifier missing precision"));
        }
        options.precision = p
            .to_string()
            .parse()
            .map_err(|_| raise("ValueError", "Too many decimal digits in format string"))?;
    }
    Ok(string(python_humanize_rs::scientific(x, &options)))
}
