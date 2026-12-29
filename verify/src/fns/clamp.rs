use crate::pynum::{check_float_range, py_number};
use crate::*;
use python_humanize_rs::{ClampOptions, Number};

fn bound(v: Option<Py>, value: &Py, op: &str) -> Result<Option<Number>, String> {
    let Some(v) = v else {
        return Ok(None);
    };
    match py_number(&v) {
        Some(n) => Ok(Some(n)),
        None => Err(raise(
            "TypeError",
            format!(
                "'{op}' not supported between instances of '{}' and '{}'",
                value.tp_name(),
                v.tp_name()
            ),
        )),
    }
}

/// `clamp`.
pub fn clamp(
    value: Value,
    format: Option<Value>,
    floor: Option<Value>,
    ceil: Option<Value>,
    floor_token: Option<Value>,
    ceil_token: Option<Value>,
) -> Result<Value, String> {
    let value = Py::from_json(&value);
    if value == Py::None {
        return Ok(Value::Null);
    }
    let Some(n) = py_number(&value) else {
        return Err(raise(
            "TypeError",
            format!("must be real number, not {}", value.tp_name()),
        ));
    };
    check_float_range(&n, &value)?;
    if n.to_f64().is_nan() || n.to_f64().is_infinite() {
        return python_humanize_rs::clamp(n, &ClampOptions::default())
            .map(string)
            .map_err(lib_err);
    }
    let compare = |limit: &Option<Number>| {
        let options = ClampOptions {
            floor: limit.clone(),
            ..ClampOptions::default()
        };
        python_humanize_rs::clamp(n.clone(), &options).map_err(lib_err)
    };
    let floor_obj = opt(&floor);
    let floor = bound(floor_obj.clone(), &value, "<")?;
    compare(&floor)?;
    let below = floor.as_ref().is_some_and(|f| n < *f);
    let ceil_obj = if below { None } else { opt(&ceil) };
    let ceil = bound(ceil_obj.clone(), &value, ">")?;
    compare(&ceil)?;
    let above = ceil.as_ref().is_some_and(|c| n > *c);
    let format = match opt(&format) {
        None => ClampOptions::default().format,
        Some(Py::Str(f)) => f,
        Some(_) => {
            return Err(raise(
                "ValueError",
                "Invalid format. Must be either a valid formatting string, or a function that accepts value and returns a string.",
            ));
        }
    };
    let token = |t: Option<Value>, default: &str| match opt(&t) {
        None => Ok(default.to_string()),
        Some(Py::Str(s)) => Ok(s),
        Some(other) => Err(other),
    };
    let floor_token = token(floor_token, "<");
    let ceil_token = token(ceil_token, ">");
    let options = ClampOptions {
        format,
        floor,
        ceil,
        floor_token: floor_token.clone().unwrap_or_default(),
        ceil_token: ceil_token.clone().unwrap_or_default(),
    };
    let shown = if below {
        floor_obj.as_ref()
    } else if above {
        ceil_obj.as_ref()
    } else {
        Some(&value)
    };
    let text = match shown {
        Some(Py::Bool(b)) => {
            let token = if below {
                &options.floor_token
            } else if above {
                &options.ceil_token
            } else {
                ""
            };
            bool_clamp(n, &options, token, *b)?
        }
        _ => python_humanize_rs::clamp(n, &options).map_err(lib_err)?,
    };
    let used = if below {
        Some(floor_token)
    } else if above {
        Some(ceil_token)
    } else {
        None
    };
    if let Some(Err(token)) = used {
        let message = match &token {
            Py::List(_) | Py::Tuple(_) => {
                let t = token.type_name();
                format!("can only concatenate {t} (not \"str\") to {t}")
            }
            _ => format!(
                "unsupported operand type(s) for +: '{}' and 'str'",
                token.type_name()
            ),
        };
        return Err(raise("TypeError", message));
    }
    Ok(string(text))
}

fn bool_clamp(n: Number, options: &ClampOptions, token: &str, b: bool) -> Result<String, String> {
    python_humanize_rs::clamp(n, options).map_err(|e| {
        lib_err(e)
            .replace("of type 'int'", "of type 'bool'")
            .replace("'int' object", "'bool' object")
    })?;
    let shown = if b { "True" } else { "False" };
    let one = |field: &str| {
        let single = ClampOptions {
            format: format!("{{{field}}}"),
            ..ClampOptions::default()
        };
        python_humanize_rs::clamp(Number::from(i64::from(b)), &single).map_err(lib_err)
    };
    let mut out = String::from(token);
    let chars: Vec<char> = options.format.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '{' if chars.get(i + 1) == Some(&'{') => {
                out.push('{');
                i += 2;
            }
            '}' => {
                out.push('}');
                i += 2;
            }
            '{' => {
                let mut depth = 1;
                let mut j = i + 1;
                while depth > 0 {
                    match chars[j] {
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        _ => {}
                    }
                    j += 1;
                }
                let field: String = chars[i + 1..j - 1].iter().collect();
                out.push_str(&bool_field(&field, shown).map_or_else(|| one(&field), Ok)?);
                i = j;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    Ok(out)
}

fn bool_field(field: &str, shown: &str) -> Option<String> {
    let name_end = field.find(['!', ':']).unwrap_or(field.len());
    if !field[..name_end].chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let rest = &field[name_end..];
    let (conversion, spec) = match rest.strip_prefix('!') {
        Some(r) => (
            true,
            r.get(1..).unwrap_or("").strip_prefix(':').unwrap_or(""),
        ),
        None => (false, rest.strip_prefix(':').unwrap_or("")),
    };
    if !conversion {
        return spec.is_empty().then(|| shown.to_string());
    }
    let spec: Vec<char> = spec.chars().collect();
    let (fill, align, mut k) = match (spec.first(), spec.get(1)) {
        (Some(&f), Some(&a)) if "<>^".contains(a) => (f, a, 2),
        (Some(&a), _) if "<>^".contains(a) => (' ', a, 1),
        _ => (' ', '<', 0),
    };
    let digits = |k: &mut usize| {
        let start = *k;
        while spec.get(*k).is_some_and(char::is_ascii_digit) {
            *k += 1;
        }
        spec[start..*k]
            .iter()
            .collect::<String>()
            .parse::<usize>()
            .ok()
    };
    if spec.get(k) == Some(&'0') {
        return None;
    }
    let width = digits(&mut k).unwrap_or(0);
    let precision = if spec.get(k) == Some(&'.') {
        k += 1;
        Some(digits(&mut k)?)
    } else {
        None
    };
    if spec.get(k) == Some(&'s') {
        k += 1;
    }
    if k != spec.len() {
        return None;
    }
    let text: String = shown
        .chars()
        .take(precision.unwrap_or(usize::MAX))
        .collect();
    let pad = width.saturating_sub(text.chars().count());
    let (left, right) = match align {
        '>' => (pad, 0),
        '^' => (pad / 2, pad - pad / 2),
        _ => (0, pad),
    };
    let fill = |count| std::iter::repeat_n(fill, count).collect::<String>();
    Some(format!("{}{text}{}", fill(left), fill(right)))
}
