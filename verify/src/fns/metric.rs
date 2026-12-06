use crate::pynum::{check_float_range, py_int, py_number, truthy};
use crate::*;
use python_humanize_rs::{MetricOptions, Number};

/// `metric`.
pub fn metric(
    value: Value,
    unit: Option<Value>,
    precision: Option<Value>,
) -> Result<Value, String> {
    let value = Py::from_json(&value);
    let Some(n) = py_number(&value) else {
        return Err(raise(
            "TypeError",
            format!("must be real number, not {}", value.type_name()),
        ));
    };
    check_float_range(&n, &value)?;
    let x = n.to_f64();
    if !x.is_finite() {
        return python_humanize_rs::metric(n, &MetricOptions::default())
            .map(string)
            .map_err(lib_err);
    }
    let scientific = x != 0.0 && {
        let exponent = x.abs().log10().floor();
        !(-30.0..33.0).contains(&exponent)
    };
    let mut options = MetricOptions::default();
    if let Some(p) = opt(&precision) {
        if !matches!(
            p,
            Py::Int(_) | Py::Bool(_) | Py::Float(_) | Py::Decimal(_) | Py::Fraction(..)
        ) {
            return Err(raise(
                "TypeError",
                format!(
                    "unsupported operand type(s) for -: '{}' and 'int'",
                    p.tp_name()
                ),
            ));
        }
        let p = py_int(&p)?;
        if p < Number::from(0) {
            return Err(raise("ValueError", "Format specifier missing precision"));
        }
        options.precision = p.to_string().parse().unwrap_or(usize::MAX);
    }
    let mut suffix = String::new();
    let mut not_str = None;
    if let Some(unit) = opt(&unit) {
        if !matches!(unit, Py::Str(_)) {
            not_str = Some(unit.tp_name());
        }
        if matches!(unit, Py::Str(_)) || truthy(&unit) {
            options.unit = py_str(&unit);
        } else {
            suffix = py_str(&unit);
        }
    }
    let out = python_humanize_rs::metric(n, &options).map_err(lib_err)?;
    if let (true, Some(name)) = (scientific, not_str) {
        return Err(raise(
            "TypeError",
            format!("can only concatenate str (not \"{name}\") to str"),
        ));
    }
    Ok(string(out + &suffix))
}
