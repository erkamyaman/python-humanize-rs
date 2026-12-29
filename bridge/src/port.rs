//! The Rust port of `src/humanize_verify.py`.
//!
//! Each function calls the glue in `python-humanize-verify`, which reads the arguments the way
//! humanize does and calls the `python-humanize-rs` API.

#![forbid(unsafe_code)]

/// Port of `activate` (`src/humanize_verify.py:135`).
pub fn activate(locale: serde_json::Value) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::activate(locale)
}

/// Port of `thousands_separator` (`src/humanize_verify.py:140`).
pub fn thousands_separator(locale: serde_json::Value) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::thousands_separator(locale)
}

/// Port of `decimal_separator` (`src/humanize_verify.py:144`).
pub fn decimal_separator(locale: serde_json::Value) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::decimal_separator(locale)
}

/// Port of `naturalsize` (`src/humanize_verify.py:148`).
///
/// `binary` defaults to `None` in the source.
///
/// `gnu` defaults to `None` in the source.
///
/// `format` defaults to `None` in the source.
pub fn naturalsize(
    locale: serde_json::Value,
    value: serde_json::Value,
    binary: Option<serde_json::Value>,
    gnu: Option<serde_json::Value>,
    format: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::naturalsize(locale, value, binary, gnu, format)
}

/// Port of `natural_list` (`src/humanize_verify.py:154`).
pub fn natural_list(items: serde_json::Value) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::natural_list(items)
}

/// Port of `ordinal` (`src/humanize_verify.py:157`).
///
/// `gender` defaults to `None` in the source.
pub fn ordinal(
    locale: serde_json::Value,
    value: serde_json::Value,
    gender: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::ordinal(locale, value, gender)
}

/// Port of `intcomma` (`src/humanize_verify.py:161`).
///
/// `ndigits` defaults to `None` in the source.
pub fn intcomma(
    locale: serde_json::Value,
    value: serde_json::Value,
    ndigits: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::intcomma(locale, value, ndigits)
}

/// Port of `intword` (`src/humanize_verify.py:165`).
///
/// `format` defaults to `None` in the source.
pub fn intword(
    locale: serde_json::Value,
    value: serde_json::Value,
    format: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::intword(locale, value, format)
}

/// Port of `apnumber` (`src/humanize_verify.py:169`).
pub fn apnumber(
    locale: serde_json::Value,
    value: serde_json::Value,
) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::apnumber(locale, value)
}

/// Port of `fractional` (`src/humanize_verify.py:173`).
pub fn fractional(value: serde_json::Value) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::fractional(value)
}

/// Port of `scientific` (`src/humanize_verify.py:176`).
///
/// `precision` defaults to `None` in the source.
pub fn scientific(
    value: serde_json::Value,
    precision: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::scientific(value, precision)
}

/// Port of `clamp` (`src/humanize_verify.py:179`).
///
/// `format` defaults to `None` in the source.
///
/// `floor` defaults to `None` in the source.
///
/// `ceil` defaults to `None` in the source.
///
/// `floor_token` defaults to `None` in the source.
///
/// `ceil_token` defaults to `None` in the source.
pub fn clamp(
    value: serde_json::Value,
    format: Option<serde_json::Value>,
    floor: Option<serde_json::Value>,
    ceil: Option<serde_json::Value>,
    floor_token: Option<serde_json::Value>,
    ceil_token: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::clamp(value, format, floor, ceil, floor_token, ceil_token)
}

/// Port of `metric` (`src/humanize_verify.py:189`).
///
/// `unit` defaults to `None` in the source.
///
/// `precision` defaults to `None` in the source.
pub fn metric(
    value: serde_json::Value,
    unit: Option<serde_json::Value>,
    precision: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::metric(value, unit, precision)
}

/// Port of `naturaldelta` (`src/humanize_verify.py:192`).
///
/// `months` defaults to `None` in the source.
///
/// `minimum_unit` defaults to `None` in the source.
pub fn naturaldelta(
    locale: serde_json::Value,
    value: serde_json::Value,
    months: Option<serde_json::Value>,
    minimum_unit: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::naturaldelta(locale, value, months, minimum_unit)
}

/// Port of `naturaltime` (`src/humanize_verify.py:196`).
///
/// `future` defaults to `None` in the source.
///
/// `months` defaults to `None` in the source.
///
/// `minimum_unit` defaults to `None` in the source.
///
/// `when` defaults to `None` in the source.
///
/// `local_offset` defaults to `None` in the source.
pub fn naturaltime(
    locale: serde_json::Value,
    now: serde_json::Value,
    value: serde_json::Value,
    future: Option<serde_json::Value>,
    months: Option<serde_json::Value>,
    minimum_unit: Option<serde_json::Value>,
    when: Option<serde_json::Value>,
    local_offset: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::naturaltime(
        locale,
        now,
        value,
        future,
        months,
        minimum_unit,
        when,
        local_offset,
    )
}

/// Port of `naturalday` (`src/humanize_verify.py:215`).
///
/// `format` defaults to `None` in the source.
///
/// `local_offset` defaults to `None` in the source.
pub fn naturalday(
    locale: serde_json::Value,
    now: serde_json::Value,
    value: serde_json::Value,
    format: Option<serde_json::Value>,
    local_offset: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::naturalday(locale, now, value, format, local_offset)
}

/// Port of `naturaldate` (`src/humanize_verify.py:219`).
///
/// `local_offset` defaults to `None` in the source.
pub fn naturaldate(
    locale: serde_json::Value,
    now: serde_json::Value,
    value: serde_json::Value,
    local_offset: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::naturaldate(locale, now, value, local_offset)
}

/// Port of `precisedelta` (`src/humanize_verify.py:223`).
///
/// `minimum_unit` defaults to `None` in the source.
///
/// `suppress` defaults to `None` in the source.
///
/// `format` defaults to `None` in the source.
pub fn precisedelta(
    locale: serde_json::Value,
    now: serde_json::Value,
    value: serde_json::Value,
    minimum_unit: Option<serde_json::Value>,
    suppress: Option<serde_json::Value>,
    format: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    python_humanize_verify::fns::precisedelta(locale, now, value, minimum_unit, suppress, format)
}
