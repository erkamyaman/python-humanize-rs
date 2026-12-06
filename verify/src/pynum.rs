//! Python's `float()`, `int()` and truth value of a recorded argument, with their errors, for
//! the number functions' glue.

use crate::{Py, raise, str_repr};
use python_humanize_rs::Number;

/// The first code point of each run of ten Unicode decimal digits (Python's `Nd`, Unicode 15.1).
const DIGIT_ZEROS: [u32; 68] = [
    0x30, 0x660, 0x6f0, 0x7c0, 0x966, 0x9e6, 0xa66, 0xae6, 0xb66, 0xbe6, 0xc66, 0xce6, 0xd66,
    0xde6, 0xe50, 0xed0, 0xf20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946, 0x19d0, 0x1a80, 0x1a90,
    0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0, 0xa9f0, 0xaa50, 0xabf0, 0xff10,
    0x104a0, 0x10d30, 0x11066, 0x110f0, 0x11136, 0x111d0, 0x112f0, 0x11450, 0x114d0, 0x11650,
    0x116c0, 0x11730, 0x118e0, 0x11950, 0x11c50, 0x11d50, 0x11da0, 0x11f50, 0x16a60, 0x16ac0,
    0x16b50, 0x1d7ce, 0x1d7d8, 0x1d7e2, 0x1d7ec, 0x1d7f6, 0x1e140, 0x1e2f0, 0x1e4f0, 0x1e950,
    0x1fbf0,
];

fn unicode_digit(c: char) -> Option<u32> {
    let c = c as u32;
    DIGIT_ZEROS
        .iter()
        .find(|&&z| (z..z + 10).contains(&c))
        .map(|z| c - z)
}

fn is_unicode_space(c: char) -> bool {
    matches!(
        c,
        '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}'
    ) || matches!(
        c,
        '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
    )
}

/// CPython's `_PyUnicode_TransformDecimalAndSpaceToASCII`, then the ASCII whitespace stripped:
/// `None` when a character is neither ASCII, a decimal digit nor a space.
fn to_ascii(s: &str) -> Option<String> {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if (c as u32) < 127 {
            out.push(c);
        } else if is_unicode_space(c) {
            out.push(' ');
        } else {
            out.push(char::from_digit(unicode_digit(c)?, 10)?);
        }
    }
    Some(
        out.trim_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c'])
            .to_string(),
    )
}

/// Removes underscores that sit between two digits; `None` for any other underscore.
fn strip_underscores(s: &str) -> Option<String> {
    let mut out = String::with_capacity(s.len());
    let mut prev = '\0';
    for c in s.chars() {
        if c == '_' {
            if !prev.is_ascii_digit() {
                return None;
            }
        } else {
            if prev == '_' && !c.is_ascii_digit() {
                return None;
            }
            out.push(c);
        }
        prev = c;
    }
    (prev != '_').then_some(out)
}

fn str_to_float(s: &str) -> Option<f64> {
    let s = strip_underscores(&to_ascii(s)?)?;
    let body = s.trim_start_matches(['+', '-']);
    if s.len() - body.len() > 1 {
        return None;
    }
    s.parse().ok()
}

fn str_to_int(s: &str) -> Option<Number> {
    let s = strip_underscores(&to_ascii(s)?)?;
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

/// An `int` too large for a float raises `OverflowError` where Python converts it.
pub fn check_float_range(n: &Number, v: &Py) -> Result<(), String> {
    if matches!(v, Py::Int(_)) && n.to_f64().is_infinite() {
        return Err(raise("OverflowError", "int too large to convert to float"));
    }
    Ok(())
}

/// Python's `float(value)`.
pub fn py_float(v: &Py) -> Result<f64, String> {
    match v {
        Py::Str(s) => str_to_float(s).ok_or_else(|| {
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
        Py::Decimal(s) => py_number(v).is_none_or(|n| n != Number::from(0)) || s.contains("NaN"),
        Py::Fraction(n, _) => n.trim_start_matches('-') != "0",
        _ => true,
    }
}
