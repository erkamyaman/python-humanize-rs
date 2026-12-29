use crate::pynum::{caught, py_float, py_int};
use crate::*;
use python_humanize_rs::{ClampOptions, ScientificOptions};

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
        let p = py_int(&p)?.to_string();
        let check = ClampOptions {
            format: format!("{{:.{p}e}}"),
            ..Default::default()
        };
        python_humanize_rs::clamp(1, &check).map_err(lib_err)?;
        options.precision = p.parse().unwrap_or(usize::MAX);
    }
    Ok(string(python_humanize_rs::scientific(x, &options)))
}
