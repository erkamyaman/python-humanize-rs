use crate::pynum::{caught, py_float, py_int, py_number};
use crate::*;
use python_humanize_rs::text::decimal_digit;
use python_humanize_rs::{ClampOptions, Number};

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
        Some(d) if n.trunc().is_some() => Some(places(&n, &value, &py_str(&d))?),
        _ => None,
    };
    Ok(string(locale.intcomma(n, ndigits)))
}

fn places(n: &Number, value: &Py, ndigits: &str) -> Result<usize, String> {
    let options = ClampOptions {
        format: format!("{{:,.{}f}}", ndigits.replace(['{', '}'], "(")),
        ..Default::default()
    };
    let too_large = n.to_f64().is_infinite();
    let shown = if too_large { 1.into() } else { n.clone() };
    python_humanize_rs::clamp(shown, &options).map_err(|e| {
        let e = lib_err(e);
        match value {
            Py::Bool(_) => e.replace("of type 'int'", "of type 'bool'"),
            _ => e,
        }
    })?;
    if too_large {
        return Err(raise("OverflowError", "int too large to convert to float"));
    }
    let digits = ndigits.chars().filter_map(decimal_digit);
    Ok(digits.fold(0, |n, digit| n * 10 + digit as usize))
}
