use crate::*;

/// `natural_list`: iterates `items` as Python does and writes each item with `str()`.
pub fn natural_list(items: Value) -> Result<Value, String> {
    let items: Vec<String> = match Py::from_json(&items) {
        Py::List(v) | Py::Tuple(v) | Py::Set(v) => v.iter().map(py_str).collect(),
        Py::Str(s) => s.chars().map(String::from).collect(),
        Py::Dict(pairs) => pairs.iter().map(|(k, _)| py_str(k)).collect(),
        Py::Bytes(bytes) => bytes.iter().map(u8::to_string).collect(),
        Py::Range { start, stop, step } => {
            let next = |n: &i64| n.checked_add(step);
            let inside = |n: &i64| if step > 0 { *n < stop } else { *n > stop };
            std::iter::successors(Some(start), next)
                .take_while(inside)
                .map(|n| n.to_string())
                .collect()
        }
        // The adapter receives a `$repr` marker as the plain dict it is in JSON.
        Py::Other(_, text) => ["$repr", "text"][..1 + usize::from(text.is_some())]
            .iter()
            .map(|k| k.to_string())
            .collect(),
        other => {
            return Err(raise(
                "TypeError",
                format!("'{}' object is not iterable", other.tp_name()),
            ));
        }
    };
    Ok(string(python_humanize_rs::natural_list(items)))
}
