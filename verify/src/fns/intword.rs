use crate::pynum::float_then_int;
use crate::*;
use python_humanize_rs::IntWordOptions;

/// `intword`.
pub fn intword(locale: Value, value: Value, format: Option<Value>) -> Result<Value, String> {
    let locale = locale_arg(&locale)?;
    let n = match float_then_int(&Py::from_json(&value))? {
        Ok(n) => n,
        Err(text) => return Ok(string(text)),
    };
    let mut options = IntWordOptions::default();
    match opt(&format) {
        None => {}
        Some(Py::Str(f)) => options.format = f,
        Some(other)
            if n.trunc()
                .is_some_and(|i| i >= 1000.into() || i <= (-1000).into()) =>
        {
            return Err(raise(
                "TypeError",
                format!(
                    "unsupported operand type(s) for %: '{}' and 'float'",
                    other.type_name()
                ),
            ));
        }
        Some(_) => {}
    }
    locale.intword(n, &options).map(string).map_err(lib_err)
}
