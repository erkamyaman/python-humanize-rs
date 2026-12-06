use crate::pynum::{caught, py_float, py_int, py_number};
use crate::*;
use python_humanize_rs::Number;

/// What `intcomma` formats: the value after humanize's checks, or the text it returns.
fn read_value(value: &Py, ts: &str, ds: &str) -> Result<Result<Number, String>, String> {
    let give_up = |e: String, text: String| if caught(&e) { Ok(Err(text)) } else { Err(e) };
    match value {
        Py::Str(s) => {
            let s = s.replace(ts, "").replace(ds, ".");
            let text = Py::Str(s.clone());
            let x = match py_float(&text) {
                Ok(x) => x,
                Err(e) => return give_up(e, s),
            };
            if !x.is_finite() || s.contains('.') {
                return Ok(Ok(Number::from(x)));
            }
            match py_int(&text) {
                Ok(n) => Ok(Ok(n)),
                Err(e) => give_up(e, s),
            }
        }
        Py::Int(_) | Py::Bool(_) => py_int(value).map(Ok),
        _ => match py_float(value) {
            Ok(x) if !x.is_finite() => Ok(Ok(Number::from(x))),
            Ok(x) => Ok(Ok(py_number(value).unwrap_or(Number::from(x)))),
            Err(e) => give_up(e, py_str(value)),
        },
    }
}

/// `intcomma`.
pub fn intcomma(locale: Value, value: Value, ndigits: Option<Value>) -> Result<Value, String> {
    let locale = locale_arg(&locale)?;
    let value = Py::from_json(&value);
    let n = match read_value(
        &value,
        locale.thousands_separator(),
        locale.decimal_separator(),
    )? {
        Ok(n) => n,
        Err(text) => return Ok(string(text)),
    };
    let ndigits = match opt(&ndigits) {
        None => None,
        Some(_) if n.trunc().is_none() => None,
        Some(d) => {
            let text = py_str(&d);
            let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
            if digits.is_empty() {
                return Err(raise("ValueError", "Format specifier missing precision"));
            }
            if digits.len() < text.len() {
                let type_name = match &value {
                    Py::Str(_) => number_type(&n).into(),
                    other => other.type_name(),
                };
                return Err(raise(
                    "ValueError",
                    format!(
                        "Invalid format specifier ',.{text}f' for object of type '{type_name}'"
                    ),
                ));
            }
            if number_type(&n) == "int" && n.to_f64().is_infinite() {
                return Err(raise("OverflowError", "int too large to convert to float"));
            }
            Some(
                digits
                    .parse()
                    .map_err(|_| raise("ValueError", "Too many decimal digits in format string"))?,
            )
        }
    };
    Ok(string(locale.intcomma(n, ndigits)))
}

/// `int` or `float`, for the numbers `intcomma` reads from text.
fn number_type(n: &Number) -> &'static str {
    let int = n
        .to_string()
        .bytes()
        .all(|b| b.is_ascii_digit() || b == b'-');
    if int { "int" } else { "float" }
}
