use crate::pynum::float_then_int;
use crate::*;
use python_humanize_rs::{Gender, OrdinalOptions};

/// `ordinal`.
pub fn ordinal(locale: Value, value: Value, gender: Option<Value>) -> Result<Value, String> {
    let locale = locale_arg(&locale)?;
    let gender = match opt(&gender) {
        None => Gender::Male,
        Some(Py::Str(g)) if g == "male" => Gender::Male,
        Some(_) => Gender::Female,
    };
    Ok(string(match float_then_int(&Py::from_json(&value))? {
        Ok(n) => locale.ordinal(n, &OrdinalOptions { gender }),
        Err(text) => text,
    }))
}
