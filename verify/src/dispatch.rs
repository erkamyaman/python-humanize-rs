//! Calls a verification function by name with JSON arguments, for the replay test.

use crate::{Value, fns};

/// The functions `call` knows, by their humanize names.
pub const NAMES: &[&str] = &[
    "activate",
    "thousands_separator",
    "decimal_separator",
    "naturalsize",
    "natural_list",
    "ordinal",
    "intcomma",
    "intword",
    "apnumber",
    "fractional",
    "scientific",
    "clamp",
    "metric",
    "naturaldelta",
    "naturaltime",
    "naturalday",
    "naturaldate",
    "precisedelta",
];

fn req(args: &[Value], i: usize) -> Value {
    args.get(i).cloned().unwrap_or(Value::Null)
}

fn opt(args: &[Value], i: usize) -> Option<Value> {
    args.get(i).filter(|v| !v.is_null()).cloned()
}

/// Each function's parameters in order, for placing keyword arguments.
pub const PARAMS: &[(&str, &[&str])] = &[
    ("activate", &["locale"]),
    ("thousands_separator", &["locale"]),
    ("decimal_separator", &["locale"]),
    (
        "naturalsize",
        &["locale", "value", "binary", "gnu", "format"],
    ),
    ("natural_list", &["items"]),
    ("ordinal", &["locale", "value", "gender"]),
    ("intcomma", &["locale", "value", "ndigits"]),
    ("intword", &["locale", "value", "format"]),
    ("apnumber", &["locale", "value"]),
    ("fractional", &["value"]),
    ("scientific", &["value", "precision"]),
    (
        "clamp",
        &[
            "value",
            "format",
            "floor",
            "ceil",
            "floor_token",
            "ceil_token",
        ],
    ),
    ("metric", &["value", "unit", "precision"]),
    (
        "naturaldelta",
        &["locale", "value", "months", "minimum_unit"],
    ),
    (
        "naturaltime",
        &[
            "locale",
            "now",
            "value",
            "future",
            "months",
            "minimum_unit",
            "when",
            "local_offset",
        ],
    ),
    (
        "naturalday",
        &["locale", "now", "value", "format", "local_offset"],
    ),
    ("naturaldate", &["locale", "now", "value", "local_offset"]),
    (
        "precisedelta",
        &[
            "locale",
            "now",
            "value",
            "minimum_unit",
            "suppress",
            "format",
        ],
    ),
];

/// Runs `name` on positional `args` and keyword `kwargs`, as Python would bind them.
pub fn call(
    name: &str,
    args: &[Value],
    kwargs: &serde_json::Map<String, Value>,
) -> Option<Result<Value, String>> {
    let (_, params) = PARAMS.iter().find(|(n, _)| *n == name)?;
    let mut bound: Vec<Value> = args.to_vec();
    for (key, value) in kwargs {
        let i = params.iter().position(|p| p == key)?;
        if bound.len() <= i {
            bound.resize(i + 1, Value::Null);
        }
        bound[i] = value.clone();
    }
    let args = &bound[..];
    Some(match name {
        "activate" => fns::activate(req(args, 0)),
        "thousands_separator" => fns::thousands_separator(req(args, 0)),
        "decimal_separator" => fns::decimal_separator(req(args, 0)),
        "naturalsize" => fns::naturalsize(
            req(args, 0),
            req(args, 1),
            opt(args, 2),
            opt(args, 3),
            opt(args, 4),
        ),
        "natural_list" => fns::natural_list(req(args, 0)),
        "ordinal" => fns::ordinal(req(args, 0), req(args, 1), opt(args, 2)),
        "intcomma" => fns::intcomma(req(args, 0), req(args, 1), opt(args, 2)),
        "intword" => fns::intword(req(args, 0), req(args, 1), opt(args, 2)),
        "apnumber" => fns::apnumber(req(args, 0), req(args, 1)),
        "fractional" => fns::fractional(req(args, 0)),
        "scientific" => fns::scientific(req(args, 0), opt(args, 1)),
        "clamp" => fns::clamp(
            req(args, 0),
            opt(args, 1),
            opt(args, 2),
            opt(args, 3),
            opt(args, 4),
            opt(args, 5),
        ),
        "metric" => fns::metric(req(args, 0), opt(args, 1), opt(args, 2)),
        "naturaldelta" => fns::naturaldelta(req(args, 0), req(args, 1), opt(args, 2), opt(args, 3)),
        "naturaltime" => fns::naturaltime(
            req(args, 0),
            req(args, 1),
            req(args, 2),
            opt(args, 3),
            opt(args, 4),
            opt(args, 5),
            opt(args, 6),
            opt(args, 7),
        ),
        "naturalday" => fns::naturalday(
            req(args, 0),
            req(args, 1),
            req(args, 2),
            opt(args, 3),
            opt(args, 4),
        ),
        "naturaldate" => fns::naturaldate(req(args, 0), req(args, 1), req(args, 2), opt(args, 3)),
        "precisedelta" => fns::precisedelta(
            req(args, 0),
            req(args, 1),
            req(args, 2),
            opt(args, 3),
            opt(args, 4),
            opt(args, 5),
        ),
        _ => return None,
    })
}
