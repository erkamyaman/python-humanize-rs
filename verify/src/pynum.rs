//! Python's `float()`, `int()` and truth value of a recorded argument, with their errors, for
//! the number functions' glue.

use crate::{Py, raise};
use python_humanize_rs::Number;
use python_humanize_rs::text::{number_text, parse_float, str_repr};

fn str_to_int(s: &str) -> Option<Number> {
    let s = number_text(s)?;
    let digits = s.strip_prefix(['+', '-']).unwrap_or(&s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn decimal_special(s: &str) -> Option<f64> {
    match s.trim_start_matches('-') {
        "NaN" | "sNaN" => Some(f64::NAN),
        "Infinity" if s.starts_with('-') => Some(f64::NEG_INFINITY),
        "Infinity" => Some(f64::INFINITY),
        _ => None,
    }
}

/// The value of a Python `int`, `bool`, `float`, `Decimal` or `Fraction`.
pub fn py_number(v: &Py) -> Option<Number> {
    match v {
        Py::Bool(b) => Some(Number::from(u8::from(*b))),
        Py::Int(s) => s.parse().ok(),
        Py::Float(x) => Some(Number::from(*x)),
        Py::Decimal(s) if s.contains('E') => s.parse().ok(),
        Py::Decimal(s) => decimal_special(s)
            .map(Number::from)
            .or_else(|| format!("{s}E0").parse().ok()),
        Py::Fraction(n, d) => format!("{n}/{d}").parse().ok(),
        _ => None,
    }
}

/// An `int` or `Fraction` too large for a float raises `OverflowError` where Python converts it.
pub fn check_float_range(n: &Number, v: &Py) -> Result<(), String> {
    let message = match v {
        Py::Int(_) => "int too large to convert to float",
        Py::Fraction(..) => "integer division result too large for a float",
        _ => return Ok(()),
    };
    if n.to_f64().is_infinite() {
        return Err(raise("OverflowError", message));
    }
    Ok(())
}

/// Python's `float(value)`.
pub fn py_float(v: &Py) -> Result<f64, String> {
    match v {
        Py::Str(s) => parse_float(s).ok_or_else(|| {
            raise(
                "ValueError",
                format!("could not convert string to float: {}", str_repr(s)),
            )
        }),
        Py::Decimal(s) if s.ends_with("sNaN") => {
            Err(raise("ValueError", "cannot convert signaling NaN to float"))
        }
        _ => match py_number(v) {
            Some(n) => {
                check_float_range(&n, v)?;
                Ok(n.to_f64())
            }
            None => Err(raise(
                "TypeError",
                format!(
                    "float() argument must be a string or a real number, not '{}'",
                    v.type_name()
                ),
            )),
        },
    }
}

/// Python's `int(value)`.
pub fn py_int(v: &Py) -> Result<Number, String> {
    match v {
        Py::Str(s) => str_to_int(s).ok_or_else(|| {
            raise(
                "ValueError",
                format!("invalid literal for int() with base 10: {}", str_repr(s)),
            )
        }),
        Py::Float(x) if x.is_nan() => Err(raise("ValueError", "cannot convert float NaN to integer")),
        Py::Float(x) if x.is_infinite() => Err(raise(
            "OverflowError",
            "cannot convert float infinity to integer",
        )),
        Py::Decimal(s) if s.ends_with("NaN") => {
            Err(raise("ValueError", "cannot convert NaN to integer"))
        }
        Py::Decimal(s) if s.ends_with("Infinity") => Err(raise(
            "OverflowError",
            "cannot convert Infinity to integer",
        )),
        _ => py_number(v).and_then(|n| n.trunc()).ok_or_else(|| {
            raise(
                "TypeError",
                format!(
                    "int() argument must be a string, a bytes-like object or a real number, not '{}'",
                    v.type_name()
                ),
            )
        }),
    }
}

/// Whether humanize's `except (TypeError, ValueError)` catches this error.
pub fn caught(e: &str) -> bool {
    e.starts_with("TypeError: ") || e.starts_with("ValueError: ")
}

/// The `try: float(value) ... int(value)` that `ordinal`, `intword` and `apnumber` start with:
/// `Ok(Ok(number))` to humanize (a float NaN or infinity stays a float), `Ok(Err(text))` for
/// `str(value)` when Python gives up, `Err` for what propagates.
pub fn float_then_int(v: &Py) -> Result<Result<Number, String>, String> {
    let fallback = |e: String| {
        if caught(&e) {
            Ok(Err(crate::py_str(v)))
        } else {
            Err(e)
        }
    };
    let x = match py_float(v) {
        Ok(x) => x,
        Err(e) => return fallback(e),
    };
    if !x.is_finite() {
        return Ok(Ok(Number::from(x)));
    }
    match py_int(v) {
        Ok(n) => Ok(Ok(n)),
        Err(e) => fallback(e),
    }
}

/// Python's truth value.
pub fn truthy(v: &Py) -> bool {
    match v {
        Py::None => false,
        Py::Bool(b) => *b,
        Py::Int(s) => s.trim_start_matches('-') != "0",
        Py::Float(x) => *x != 0.0,
        Py::Str(s) => !s.is_empty(),
        Py::List(items) | Py::Tuple(items) | Py::Set(items) => !items.is_empty(),
        Py::Dict(pairs) => !pairs.is_empty(),
        Py::TimeDelta(d, s, us) => (*d, *s, *us) != (0, 0, 0),
        Py::Range { start, stop, step } => {
            if *step < 0 {
                stop < start
            } else {
                start < stop
            }
        }
        Py::Bytes(bytes) => !bytes.is_empty(),
        Py::Decimal(s) => py_number(v).is_none_or(|n| n != Number::from(0)) || s.contains("NaN"),
        Py::Fraction(n, _) => n.trim_start_matches('-') != "0",
        _ => true,
    }
}
