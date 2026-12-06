use crate::pynum::{py_float, truthy};
use crate::*;
use python_humanize_rs::NaturalSizeOptions;

/// `naturalsize`.
pub fn naturalsize(
    locale: Value,
    value: Value,
    binary: Option<Value>,
    gnu: Option<Value>,
    format: Option<Value>,
) -> Result<Value, String> {
    let locale = locale_arg(&locale)?;
    let mut options = NaturalSizeOptions {
        binary: opt(&binary).is_some_and(|b| truthy(&b)),
        gnu: opt(&gnu).is_some_and(|g| truthy(&g)),
        ..Default::default()
    };
    if let Some(f) = opt(&format) {
        options.format = py_str(&f);
    }
    let x = py_float(&Py::from_json(&value))?;
    locale.naturalsize(x, &options).map(string).map_err(lib_err)
}
