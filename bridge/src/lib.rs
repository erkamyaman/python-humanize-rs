//! Python bindings for `src/humanize_verify.py`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

#![allow(clippy::too_many_arguments)]
// Without the module (a front door links the crate as a plain library) nothing calls these.
#![cfg_attr(not(feature = "python-module"), allow(dead_code, unused_imports))]

use pyo3::prelude::*;

pub mod js;
pub mod port;
pub mod pyconv;
pub mod pynum;

#[allow(unused_imports)]
use pynum::Num;

fn error(message: String) -> PyErr {
    use pyo3::exceptions as e;
    const ORIGINAL_PACKAGES: &[&str] = &["humanize_verify", "decimal"];
    /// The subclass that prints the message, made once per original class and kept, so every raise
    /// of the class gives the same type. It pickles through `_unpickled_error`, since pickle looks the
    /// name up and finds the original.
    fn printing<'py>(
        py: Python<'py>,
        class: &Bound<'py, pyo3::types::PyType>,
        base_str: &Bound<'py, PyAny>,
    ) -> Option<Bound<'py, pyo3::types::PyType>> {
        static MADE: pyo3::sync::PyOnceLock<Py<pyo3::types::PyDict>> =
            pyo3::sync::PyOnceLock::new();
        let made = MADE
            .get_or_init(py, || pyo3::types::PyDict::new(py).unbind())
            .bind(py);
        if let Ok(Some(found)) = made.get_item(class) {
            return found.cast_into().ok();
        }
        let attrs = pyo3::types::PyDict::new(py);
        attrs.set_item("__str__", base_str).ok()?;
        for key in ["__module__", "__qualname__", "__doc__"] {
            attrs.set_item(key, class.getattr(key).ok()?).ok()?;
        }
        static REDUCE: pyo3::sync::PyOnceLock<Option<Py<PyAny>>> = pyo3::sync::PyOnceLock::new();
        let reduce = REDUCE.get_or_init(py, || {
            let rebuild = NATIVE.get(py)?.bind(py).getattr("_unpickled_error").ok()?;
            let globals = pyo3::types::PyDict::new(py);
            py.run(
                cr"
def make(rebuild):
    def __reduce__(self):
        kind = f'{type(self).__module__}.{type(self).__name__}'
        state = getattr(self, '__dict__', None)
        return (rebuild, (kind, str(self)), state) if state else (rebuild, (kind, str(self)))
    return __reduce__
",
                Some(&globals),
                None,
            )
            .ok()?;
            Some(
                globals
                    .get_item("make")
                    .ok()??
                    .call1((rebuild,))
                    .ok()?
                    .unbind(),
            )
        });
        if let Some(reduce) = reduce {
            attrs.set_item("__reduce__", reduce.bind(py)).ok()?;
        }
        let built = py
            .import("builtins")
            .ok()?
            .getattr("type")
            .ok()?
            .call1((class.name().ok()?, (class,), attrs))
            .ok()?;
        let kept = made
            .call_method1("setdefault", (class, &built))
            .unwrap_or(built);
        kept.cast_into().ok()
    }
    /// The class made without running its `__init__`, for a constructor that takes other arguments
    /// than the message (or none): `__new__` keeps the message as the exception's `args`. A class
    /// whose own `__str__` reads what its `__init__` would have set is raised through a subclass of
    /// the same name and module that prints the message, so `except` on the class still catches it.
    fn without_init<'py>(
        py: Python<'py>,
        class: &Bound<'py, pyo3::types::PyType>,
        text: &str,
    ) -> Option<Bound<'py, PyAny>> {
        let builtins = py.import("builtins").ok()?;
        let base_str = builtins
            .getattr("BaseException")
            .ok()?
            .getattr("__str__")
            .ok()?;
        let target = if class.getattr("__str__").ok()?.is(&base_str) {
            class.clone()
        } else {
            printing(py, class, &base_str)?
        };
        let value = target.call_method1("__new__", (&target, text)).ok()?;
        // A `__new__` of the class's own may hand back another object: leave that one alone.
        if !value.is_instance(class).ok()? {
            return None;
        }
        // It may also drop its arguments: the message goes in `args` either way, through
        // `BaseException.args` itself, since the class may override `__setattr__`.
        builtins
            .getattr("BaseException")
            .ok()?
            .getattr("args")
            .ok()?
            .call_method1("__set__", (&value, (text,)))
            .ok()?;
        Some(value)
    }
    /// `Err("Kind: text")` for a `Kind` the match below does not know: a built-in exception's name or
    /// `package.module.Class`, called with the text, or made without its `__init__` when that takes
    /// other arguments. None when it names no `Exception` subclass or no instance can be made.
    fn named_error(kind: &str, text: &str) -> Option<PyErr> {
        Python::attach(|py| {
            // Each dotted part must be a Python identifier, by Python's own rules (`str.isidentifier`).
            let identifier = |part: &str| {
                pyo3::types::PyString::new(py, part)
                    .call_method0("isidentifier")
                    .and_then(|ok| ok.extract::<bool>())
                    .unwrap_or(false)
            };
            if !kind.split('.').all(identifier) {
                return None;
            }
            let (module, name) = kind.rsplit_once('.').unwrap_or(("builtins", kind));
            let target_mod = if module == "builtins" {
                py.import("builtins").ok()?.into_any()
            } else {
                let sys_modules = py.import("sys").ok()?.getattr("modules").ok()?;
                let top = module.split('.').next().unwrap_or(module);
                match sys_modules.get_item(module) {
                    Ok(loaded) => loaded,
                    Err(_) if ORIGINAL_PACKAGES.contains(&top) => {
                        py.import(module).ok()?.into_any()
                    }
                    Err(_) => return None,
                }
            };
            let class = target_mod.getattr(name).ok()?;
            let class = class.cast_into::<pyo3::types::PyType>().ok()?;
            if !class
                .is_subclass_of::<pyo3::exceptions::PyException>()
                .ok()?
            {
                return None;
            }
            let value = match class.call1((text,)) {
                Ok(value) if value.is_instance(&class).ok()? => value,
                _ => without_init(py, &class, text)?,
            };
            Some(PyErr::from_value(value))
        })
    }
    let (kind, text) = message.split_once(": ").unwrap_or(("", message.as_str()));
    let text = text.to_string();
    match kind {
        "TypeError" => e::PyTypeError::new_err(text),
        "KeyError" => e::PyKeyError::new_err(str_from_repr(&text).unwrap_or(text)),
        "IndexError" => e::PyIndexError::new_err(text),
        "OverflowError" => e::PyOverflowError::new_err(text),
        "ZeroDivisionError" => e::PyZeroDivisionError::new_err(text),
        "AttributeError" => e::PyAttributeError::new_err(text),
        "RuntimeError" => e::PyRuntimeError::new_err(text),
        "NotImplementedError" => e::PyNotImplementedError::new_err(text),
        "LookupError" => e::PyLookupError::new_err(text),
        "ArithmeticError" => e::PyArithmeticError::new_err(text),
        "UnicodeError" => e::PyUnicodeError::new_err(text),
        "ValueError" => e::PyValueError::new_err(text),
        _ => named_error(kind, &text).unwrap_or_else(|| e::PyValueError::new_err(message)),
    }
}

fn str_from_repr(text: &str) -> Option<String> {
    let quote = text.chars().next().filter(|&q| q == '\'' || q == '"')?;
    let inner = text.strip_prefix(quote)?.strip_suffix(quote)?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == quote {
            return None;
        }
        if c != '\\' {
            out.push(c);
            continue;
        }
        let hex = |chars: &mut std::str::Chars<'_>, n: usize| -> Option<char> {
            let digits: String = chars.take(n).collect();
            (digits.len() == n).then_some(())?;
            char::from_u32(u32::from_str_radix(&digits, 16).ok()?)
        };
        out.push(match chars.next()? {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'x' => hex(&mut chars, 2)?,
            'u' => hex(&mut chars, 4)?,
            'U' => hex(&mut chars, 8)?,
            e @ ('\\' | '\'' | '"') => e,
            _ => return None,
        });
    }
    Some(out)
}

/// The native module, kept so `error()` can name `_unpickled_error` for pickle.
static NATIVE: pyo3::sync::PyOnceLock<Py<PyModule>> = pyo3::sync::PyOnceLock::new();

/// What unpickling (or copying) an error of an original class calls: the error `error()` raises
/// for `kind: text`.
#[pyfunction]
#[pyo3(name = "_unpickled_error")]
fn unpickled_error(py: Python<'_>, kind: &str, text: &str) -> Py<PyAny> {
    error(format!("{kind}: {text}"))
        .value(py)
        .clone()
        .into_any()
        .unbind()
}

fn activate_inner(locale: Bound<'_, PyAny>) -> Result<serde_json::Value, String> {
    let locale: serde_json::Value = crate::pyconv::FromPy::from_py(&locale)?;
    let out = port::activate(locale)?;
    Ok(out)
}

/// `activate`.
#[pyfunction]
#[pyo3(name = "activate", signature = (locale))]
fn activate_py(py: Python<'_>, locale: Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    activate_inner(locale)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn thousands_separator_inner(locale: Bound<'_, PyAny>) -> Result<serde_json::Value, String> {
    let locale: serde_json::Value = crate::pyconv::FromPy::from_py(&locale)?;
    let out = port::thousands_separator(locale)?;
    Ok(out)
}

/// `thousands_separator`.
#[pyfunction]
#[pyo3(name = "thousands_separator", signature = (locale))]
fn thousands_separator_py(py: Python<'_>, locale: Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    thousands_separator_inner(locale)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn decimal_separator_inner(locale: Bound<'_, PyAny>) -> Result<serde_json::Value, String> {
    let locale: serde_json::Value = crate::pyconv::FromPy::from_py(&locale)?;
    let out = port::decimal_separator(locale)?;
    Ok(out)
}

/// `decimal_separator`.
#[pyfunction]
#[pyo3(name = "decimal_separator", signature = (locale))]
fn decimal_separator_py(py: Python<'_>, locale: Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    decimal_separator_inner(locale)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn naturalsize_inner(
    locale: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    binary: Option<Bound<'_, PyAny>>,
    gnu: Option<Bound<'_, PyAny>>,
    format: Option<Bound<'_, PyAny>>,
) -> Result<serde_json::Value, String> {
    let locale: serde_json::Value = crate::pyconv::FromPy::from_py(&locale)?;
    let value: serde_json::Value = crate::pyconv::FromPy::from_py(&value)?;
    let binary: Option<serde_json::Value> = match &binary {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let gnu: Option<serde_json::Value> = match &gnu {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let format: Option<serde_json::Value> = match &format {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let out = port::naturalsize(locale, value, binary, gnu, format)?;
    Ok(out)
}

/// `naturalsize`.
#[pyfunction]
#[pyo3(name = "naturalsize", signature = (locale, value, binary=None, gnu=None, format=None))]
fn naturalsize_py(
    py: Python<'_>,
    locale: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    binary: Option<Bound<'_, PyAny>>,
    gnu: Option<Bound<'_, PyAny>>,
    format: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    naturalsize_inner(locale, value, binary, gnu, format)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn natural_list_inner(items: Bound<'_, PyAny>) -> Result<serde_json::Value, String> {
    let items: serde_json::Value = crate::pyconv::FromPy::from_py(&items)?;
    let out = port::natural_list(items)?;
    Ok(out)
}

/// `natural_list`.
#[pyfunction]
#[pyo3(name = "natural_list", signature = (items))]
fn natural_list_py(py: Python<'_>, items: Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    natural_list_inner(items)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn ordinal_inner(
    locale: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    gender: Option<Bound<'_, PyAny>>,
) -> Result<serde_json::Value, String> {
    let locale: serde_json::Value = crate::pyconv::FromPy::from_py(&locale)?;
    let value: serde_json::Value = crate::pyconv::FromPy::from_py(&value)?;
    let gender: Option<serde_json::Value> = match &gender {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let out = port::ordinal(locale, value, gender)?;
    Ok(out)
}

/// `ordinal`.
#[pyfunction]
#[pyo3(name = "ordinal", signature = (locale, value, gender=None))]
fn ordinal_py(
    py: Python<'_>,
    locale: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    gender: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    ordinal_inner(locale, value, gender)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn intcomma_inner(
    locale: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    ndigits: Option<Bound<'_, PyAny>>,
) -> Result<serde_json::Value, String> {
    let locale: serde_json::Value = crate::pyconv::FromPy::from_py(&locale)?;
    let value: serde_json::Value = crate::pyconv::FromPy::from_py(&value)?;
    let ndigits: Option<serde_json::Value> = match &ndigits {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let out = port::intcomma(locale, value, ndigits)?;
    Ok(out)
}

/// `intcomma`.
#[pyfunction]
#[pyo3(name = "intcomma", signature = (locale, value, ndigits=None))]
fn intcomma_py(
    py: Python<'_>,
    locale: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    ndigits: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    intcomma_inner(locale, value, ndigits)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn intword_inner(
    locale: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    format: Option<Bound<'_, PyAny>>,
) -> Result<serde_json::Value, String> {
    let locale: serde_json::Value = crate::pyconv::FromPy::from_py(&locale)?;
    let value: serde_json::Value = crate::pyconv::FromPy::from_py(&value)?;
    let format: Option<serde_json::Value> = match &format {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let out = port::intword(locale, value, format)?;
    Ok(out)
}

/// `intword`.
#[pyfunction]
#[pyo3(name = "intword", signature = (locale, value, format=None))]
fn intword_py(
    py: Python<'_>,
    locale: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    format: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    intword_inner(locale, value, format)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn apnumber_inner(
    locale: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
) -> Result<serde_json::Value, String> {
    let locale: serde_json::Value = crate::pyconv::FromPy::from_py(&locale)?;
    let value: serde_json::Value = crate::pyconv::FromPy::from_py(&value)?;
    let out = port::apnumber(locale, value)?;
    Ok(out)
}

/// `apnumber`.
#[pyfunction]
#[pyo3(name = "apnumber", signature = (locale, value))]
fn apnumber_py(
    py: Python<'_>,
    locale: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    apnumber_inner(locale, value)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn fractional_inner(value: Bound<'_, PyAny>) -> Result<serde_json::Value, String> {
    let value: serde_json::Value = crate::pyconv::FromPy::from_py(&value)?;
    let out = port::fractional(value)?;
    Ok(out)
}

/// `fractional`.
#[pyfunction]
#[pyo3(name = "fractional", signature = (value))]
fn fractional_py(py: Python<'_>, value: Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    fractional_inner(value)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn scientific_inner(
    value: Bound<'_, PyAny>,
    precision: Option<Bound<'_, PyAny>>,
) -> Result<serde_json::Value, String> {
    let value: serde_json::Value = crate::pyconv::FromPy::from_py(&value)?;
    let precision: Option<serde_json::Value> = match &precision {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let out = port::scientific(value, precision)?;
    Ok(out)
}

/// `scientific`.
#[pyfunction]
#[pyo3(name = "scientific", signature = (value, precision=None))]
fn scientific_py(
    py: Python<'_>,
    value: Bound<'_, PyAny>,
    precision: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    scientific_inner(value, precision)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn clamp_inner(
    value: Bound<'_, PyAny>,
    format: Option<Bound<'_, PyAny>>,
    floor: Option<Bound<'_, PyAny>>,
    ceil: Option<Bound<'_, PyAny>>,
    floor_token: Option<Bound<'_, PyAny>>,
    ceil_token: Option<Bound<'_, PyAny>>,
) -> Result<serde_json::Value, String> {
    let value: serde_json::Value = crate::pyconv::FromPy::from_py(&value)?;
    let format: Option<serde_json::Value> = match &format {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let floor: Option<serde_json::Value> = match &floor {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let ceil: Option<serde_json::Value> = match &ceil {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let floor_token: Option<serde_json::Value> = match &floor_token {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let ceil_token: Option<serde_json::Value> = match &ceil_token {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let out = port::clamp(value, format, floor, ceil, floor_token, ceil_token)?;
    Ok(out)
}

/// `clamp`.
#[pyfunction]
#[pyo3(name = "clamp", signature = (value, format=None, floor=None, ceil=None, floor_token=None, ceil_token=None))]
fn clamp_py(
    py: Python<'_>,
    value: Bound<'_, PyAny>,
    format: Option<Bound<'_, PyAny>>,
    floor: Option<Bound<'_, PyAny>>,
    ceil: Option<Bound<'_, PyAny>>,
    floor_token: Option<Bound<'_, PyAny>>,
    ceil_token: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    clamp_inner(value, format, floor, ceil, floor_token, ceil_token)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn metric_inner(
    value: Bound<'_, PyAny>,
    unit: Option<Bound<'_, PyAny>>,
    precision: Option<Bound<'_, PyAny>>,
) -> Result<serde_json::Value, String> {
    let value: serde_json::Value = crate::pyconv::FromPy::from_py(&value)?;
    let unit: Option<serde_json::Value> = match &unit {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let precision: Option<serde_json::Value> = match &precision {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let out = port::metric(value, unit, precision)?;
    Ok(out)
}

/// `metric`.
#[pyfunction]
#[pyo3(name = "metric", signature = (value, unit=None, precision=None))]
fn metric_py(
    py: Python<'_>,
    value: Bound<'_, PyAny>,
    unit: Option<Bound<'_, PyAny>>,
    precision: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    metric_inner(value, unit, precision)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn naturaldelta_inner(
    locale: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    months: Option<Bound<'_, PyAny>>,
    minimum_unit: Option<Bound<'_, PyAny>>,
) -> Result<serde_json::Value, String> {
    let locale: serde_json::Value = crate::pyconv::FromPy::from_py(&locale)?;
    let value: serde_json::Value = crate::pyconv::FromPy::from_py(&value)?;
    let months: Option<serde_json::Value> = match &months {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let minimum_unit: Option<serde_json::Value> = match &minimum_unit {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let out = port::naturaldelta(locale, value, months, minimum_unit)?;
    Ok(out)
}

/// `naturaldelta`.
#[pyfunction]
#[pyo3(name = "naturaldelta", signature = (locale, value, months=None, minimum_unit=None))]
fn naturaldelta_py(
    py: Python<'_>,
    locale: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    months: Option<Bound<'_, PyAny>>,
    minimum_unit: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    naturaldelta_inner(locale, value, months, minimum_unit)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn naturaltime_inner(
    locale: Bound<'_, PyAny>,
    now: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    future: Option<Bound<'_, PyAny>>,
    months: Option<Bound<'_, PyAny>>,
    minimum_unit: Option<Bound<'_, PyAny>>,
    when: Option<Bound<'_, PyAny>>,
    local_offset: Option<Bound<'_, PyAny>>,
) -> Result<serde_json::Value, String> {
    let locale: serde_json::Value = crate::pyconv::FromPy::from_py(&locale)?;
    let now: serde_json::Value = crate::pyconv::FromPy::from_py(&now)?;
    let value: serde_json::Value = crate::pyconv::FromPy::from_py(&value)?;
    let future: Option<serde_json::Value> = match &future {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let months: Option<serde_json::Value> = match &months {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let minimum_unit: Option<serde_json::Value> = match &minimum_unit {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let when: Option<serde_json::Value> = match &when {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let local_offset: Option<serde_json::Value> = match &local_offset {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let out = port::naturaltime(
        locale,
        now,
        value,
        future,
        months,
        minimum_unit,
        when,
        local_offset,
    )?;
    Ok(out)
}

/// `naturaltime`.
#[pyfunction]
#[pyo3(name = "naturaltime", signature = (locale, now, value, future=None, months=None, minimum_unit=None, when=None, local_offset=None))]
fn naturaltime_py(
    py: Python<'_>,
    locale: Bound<'_, PyAny>,
    now: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    future: Option<Bound<'_, PyAny>>,
    months: Option<Bound<'_, PyAny>>,
    minimum_unit: Option<Bound<'_, PyAny>>,
    when: Option<Bound<'_, PyAny>>,
    local_offset: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    naturaltime_inner(
        locale,
        now,
        value,
        future,
        months,
        minimum_unit,
        when,
        local_offset,
    )
    .map_err(error)
    .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn naturalday_inner(
    locale: Bound<'_, PyAny>,
    now: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    format: Option<Bound<'_, PyAny>>,
    local_offset: Option<Bound<'_, PyAny>>,
) -> Result<serde_json::Value, String> {
    let locale: serde_json::Value = crate::pyconv::FromPy::from_py(&locale)?;
    let now: serde_json::Value = crate::pyconv::FromPy::from_py(&now)?;
    let value: serde_json::Value = crate::pyconv::FromPy::from_py(&value)?;
    let format: Option<serde_json::Value> = match &format {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let local_offset: Option<serde_json::Value> = match &local_offset {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let out = port::naturalday(locale, now, value, format, local_offset)?;
    Ok(out)
}

/// `naturalday`.
#[pyfunction]
#[pyo3(name = "naturalday", signature = (locale, now, value, format=None, local_offset=None))]
fn naturalday_py(
    py: Python<'_>,
    locale: Bound<'_, PyAny>,
    now: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    format: Option<Bound<'_, PyAny>>,
    local_offset: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    naturalday_inner(locale, now, value, format, local_offset)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn naturaldate_inner(
    locale: Bound<'_, PyAny>,
    now: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    local_offset: Option<Bound<'_, PyAny>>,
) -> Result<serde_json::Value, String> {
    let locale: serde_json::Value = crate::pyconv::FromPy::from_py(&locale)?;
    let now: serde_json::Value = crate::pyconv::FromPy::from_py(&now)?;
    let value: serde_json::Value = crate::pyconv::FromPy::from_py(&value)?;
    let local_offset: Option<serde_json::Value> = match &local_offset {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let out = port::naturaldate(locale, now, value, local_offset)?;
    Ok(out)
}

/// `naturaldate`.
#[pyfunction]
#[pyo3(name = "naturaldate", signature = (locale, now, value, local_offset=None))]
fn naturaldate_py(
    py: Python<'_>,
    locale: Bound<'_, PyAny>,
    now: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    local_offset: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    naturaldate_inner(locale, now, value, local_offset)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn precisedelta_inner(
    locale: Bound<'_, PyAny>,
    now: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    minimum_unit: Option<Bound<'_, PyAny>>,
    suppress: Option<Bound<'_, PyAny>>,
    format: Option<Bound<'_, PyAny>>,
) -> Result<serde_json::Value, String> {
    let locale: serde_json::Value = crate::pyconv::FromPy::from_py(&locale)?;
    let now: serde_json::Value = crate::pyconv::FromPy::from_py(&now)?;
    let value: serde_json::Value = crate::pyconv::FromPy::from_py(&value)?;
    let minimum_unit: Option<serde_json::Value> = match &minimum_unit {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let suppress: Option<serde_json::Value> = match &suppress {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let format: Option<serde_json::Value> = match &format {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let out = port::precisedelta(locale, now, value, minimum_unit, suppress, format)?;
    Ok(out)
}

/// `precisedelta`.
#[pyfunction]
#[pyo3(name = "precisedelta", signature = (locale, now, value, minimum_unit=None, suppress=None, format=None))]
fn precisedelta_py(
    py: Python<'_>,
    locale: Bound<'_, PyAny>,
    now: Bound<'_, PyAny>,
    value: Bound<'_, PyAny>,
    minimum_unit: Option<Bound<'_, PyAny>>,
    suppress: Option<Bound<'_, PyAny>>,
    format: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    precisedelta_inner(locale, now, value, minimum_unit, suppress, format)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

#[cfg(feature = "python-module")]
#[pymodule]
#[pyo3(name = "_native")]
fn native_module(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let _ = crate::NATIVE.set(m.py(), m.clone().unbind());
    m.add_function(wrap_pyfunction!(crate::unpickled_error, m)?)?;
    m.add_function(wrap_pyfunction!(crate::activate_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::thousands_separator_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::decimal_separator_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::naturalsize_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::natural_list_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::ordinal_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::intcomma_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::intword_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::apnumber_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::fractional_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::scientific_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::clamp_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::metric_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::naturaldelta_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::naturaltime_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::naturalday_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::naturaldate_py, m)?)?;
    m.add_function(wrap_pyfunction!(crate::precisedelta_py, m)?)?;
    Ok(())
}
