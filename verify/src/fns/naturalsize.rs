use crate::pynum::{py_float, truthy};
use crate::*;
use python_humanize_rs::{Error, NaturalSizeOptions};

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
    let x = py_float(&Py::from_json(&value))?;
    let mut wrong = None;
    match opt(&format) {
        None => {}
        Some(Py::Str(format)) => options.format = format,
        Some(Py::Int(_) | Py::Float(_) | Py::Bool(_) | Py::Fraction(..)) => {
            wrong = Some("+: 'float' and 'str'".to_string());
        }
        Some(other) => wrong = Some(format!("%: '{}' and 'float'", other.tp_name())),
    }
    if wrong.is_some() {
        options.format.clear();
    }
    let text = locale.naturalsize(x, &options);
    match (text, wrong) {
        (Err(Error::InvalidFormat { .. }), Some(types)) => Err(raise(
            "TypeError",
            format!("unsupported operand type(s) for {types}"),
        )),
        (text, _) => text.map(string).map_err(lib_err),
    }
}
