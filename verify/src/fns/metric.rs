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
            format!("must be real number, not {}", value.tp_name()),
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
        options.precision = figures(p, scientific)?;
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

fn figures(precision: Py, scientific: bool) -> Result<usize, String> {
    let precision = match precision {
        Py::Float(p) if !scientific => Py::Float(p.max(0.0)),
        Py::Float(p) if p > 0.0 => Py::Float(p.max(1.0)),
        Py::Int(_) | Py::Bool(_) | Py::Float(_) | Py::Decimal(_) | Py::Fraction(..) => precision,
        _ => {
            return Err(raise(
                "TypeError",
                format!(
                    "unsupported operand type(s) for -: '{}' and 'int'",
                    precision.tp_name()
                ),
            ));
        }
    };
    let figures = py_int(&precision)?;
    if figures < Number::from(0) {
        return Ok(0);
    }
    Ok(figures.to_string().parse().unwrap_or(usize::MAX))
}
