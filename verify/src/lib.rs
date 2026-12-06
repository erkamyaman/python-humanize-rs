//! The verification surface: one function per function of `original/humanize_verify.py`, taking
//! the arguments as Python gave them (JSON values with rust-anything's markers for `datetime`,
//! `timedelta`, big ints, floats with integer values and the like). Each reads its arguments the
//! way humanize reads them, calls the `python-humanize-rs` API, and returns what humanize returns
//! or the exception it raises as `"Class: message"`. `rust-anything diff` runs these through
//! PyO3; `tests/recorded.rs` runs them on the recorded cases without Python.

#![forbid(unsafe_code)]

pub mod dispatch;
pub mod fns;
mod printable;
pub mod pynum;

pub use serde_json::{Map, Value};

/// A Python value, decoded from a recorded argument.
#[derive(Debug, Clone, PartialEq)]
pub enum Py {
    None,
    Bool(bool),
    /// An `int`, as its decimal digits with an optional leading `-` (Python ints have no size
    /// limit).
    Int(String),
    Float(f64),
    Str(String),
    List(Vec<Py>),
    Tuple(Vec<Py>),
    Set(Vec<Py>),
    /// A `dict`, in insertion order.
    Dict(Vec<(Py, Py)>),
    /// A `datetime`, as `datetime.isoformat()` gave it.
    DateTime(String),
    /// A `date`, as `date.isoformat()` gave it.
    Date(String),
    /// A `time`, as `time.isoformat()` gave it.
    Time(String),
    /// A `timedelta`: days, seconds (0 to 86399) and microseconds (0 to 999999).
    TimeDelta(i64, i64, i64),
    /// A `decimal.Decimal`, as `str()` gave it.
    Decimal(String),
    /// A `fractions.Fraction`: numerator and denominator.
    Fraction(String, String),
    /// Some other object with attributes (`{"$object": name, "attrs": {...}}`).
    Object(String, Vec<(String, Py)>),
    /// Anything else, by its type name and `repr()` when recorded.
    Other(String, Option<String>),
}

impl Py {
    /// Decodes a recorded argument.
    pub fn from_json(v: &Value) -> Py {
        match v {
            Value::Null => Py::None,
            Value::Bool(b) => Py::Bool(*b),
            Value::Number(n) => {
                if n.is_i64() || n.is_u64() {
                    Py::Int(n.to_string())
                } else {
                    Py::Float(n.as_f64().unwrap_or(f64::NAN))
                }
            }
            Value::String(s) => Py::Str(s.clone()),
            Value::Array(items) => Py::List(items.iter().map(Py::from_json).collect()),
            Value::Object(o) => Py::from_object(o),
        }
    }

    fn from_object(o: &Map<String, Value>) -> Py {
        if o.len() == 2 {
            if let (Some(Value::String(name)), Some(Value::Object(attrs))) =
                (o.get("$object"), o.get("attrs"))
            {
                return Py::Object(
                    name.clone(),
                    attrs
                        .iter()
                        .map(|(k, v)| (k.clone(), Py::from_json(v)))
                        .collect(),
                );
            }
            if let (Some(Value::String(name)), Some(Value::String(text))) =
                (o.get("$repr"), o.get("text"))
            {
                return Py::Other(name.clone(), Some(text.clone()));
            }
        }
        if o.len() == 1 {
            let (key, inner) = o.iter().next().unwrap_or_else(|| unreachable!());
            let text = || inner.as_str().unwrap_or_default().to_string();
            let list = || {
                inner
                    .as_array()
                    .map(|items| items.iter().map(Py::from_json).collect())
                    .unwrap_or_default()
            };
            match key.as_str() {
                "$int" => return Py::Int(text()),
                "$float" => return Py::Float(text().parse().unwrap_or(f64::NAN)),
                "$num" => {
                    return Py::Float(match inner.as_str() {
                        Some("Infinity") => f64::INFINITY,
                        Some("-Infinity") => f64::NEG_INFINITY,
                        Some("-0") => -0.0,
                        _ => f64::NAN,
                    });
                }
                "$tuple" => return Py::Tuple(list()),
                "$set" => return Py::Set(list()),
                "$datetime" => return Py::DateTime(text()),
                "$date" => return Py::Date(text()),
                "$time" => return Py::Time(text()),
                "$decimal" => return Py::Decimal(text()),
                "$timedelta" => {
                    let part = |i: usize| inner.get(i).and_then(Value::as_i64).unwrap_or(0);
                    return Py::TimeDelta(part(0), part(1), part(2));
                }
                "$fraction" => {
                    let part = |i: usize| {
                        inner
                            .get(i)
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string()
                    };
                    return Py::Fraction(part(0), part(1));
                }
                "$dict" => {
                    let pairs = inner
                        .as_array()
                        .map(|items| {
                            items
                                .iter()
                                .map(|p| {
                                    (
                                        Py::from_json(p.get(0).unwrap_or(&Value::Null)),
                                        Py::from_json(p.get(1).unwrap_or(&Value::Null)),
                                    )
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    return Py::Dict(pairs);
                }
                "$repr" => return Py::Other(text(), None),
                _ => {}
            }
        }
        Py::Dict(
            o.iter()
                .map(|(k, v)| (Py::Str(k.clone()), Py::from_json(v)))
                .collect(),
        )
    }

    /// `type(value).__name__`.
    pub fn type_name(&self) -> String {
        match self {
            Py::None => "NoneType".into(),
            Py::Bool(_) => "bool".into(),
            Py::Int(_) => "int".into(),
            Py::Float(_) => "float".into(),
            Py::Str(_) => "str".into(),
            Py::List(_) => "list".into(),
            Py::Tuple(_) => "tuple".into(),
            Py::Set(_) => "set".into(),
            Py::Dict(_) => "dict".into(),
            Py::DateTime(_) => "datetime".into(),
            Py::Date(_) => "date".into(),
            Py::Time(_) => "time".into(),
            Py::TimeDelta(..) => "timedelta".into(),
            Py::Decimal(_) => "Decimal".into(),
            Py::Fraction(..) => "Fraction".into(),
            Py::Object(..) => "SimpleNamespace".into(),
            Py::Other(name, _) => name.clone(),
        }
    }

    /// The type's name as Python's error messages give it (`tp_name`): with the module for the
    /// C types of `datetime` and `decimal` and for `SimpleNamespace`, as in
    /// `'datetime.datetime' object is not iterable`.
    pub fn tp_name(&self) -> String {
        match self {
            Py::DateTime(_) => "datetime.datetime".into(),
            Py::Date(_) => "datetime.date".into(),
            Py::Time(_) => "datetime.time".into(),
            Py::TimeDelta(..) => "datetime.timedelta".into(),
            Py::Decimal(_) => "decimal.Decimal".into(),
            Py::Object(..) => "types.SimpleNamespace".into(),
            other => other.type_name(),
        }
    }
}

/// An optional argument: `None` when left out or given as `None` (the adapter then uses
/// humanize's default).
pub fn opt(v: &Option<Value>) -> Option<Py> {
    v.as_ref().map(Py::from_json).filter(|p| *p != Py::None)
}

/// A Python exception as `"Class: message"`.
pub fn raise(class: &str, msg: impl std::fmt::Display) -> String {
    format!("{class}: {msg}")
}

/// A Python `str` result.
pub fn string(s: impl Into<String>) -> Value {
    Value::String(s.into())
}

/// The `locale` argument as `humanize.activate` reads it.
pub fn locale_arg(v: &Value) -> Result<python_humanize_rs::Locale, String> {
    match Py::from_json(v) {
        Py::None => Ok(python_humanize_rs::Locale::english()),
        Py::Str(name) => python_humanize_rs::Locale::new(&name).map_err(lib_err),
        other => Err(raise(
            "AttributeError",
            format!("'{}' object has no attribute 'startswith'", other.tp_name()),
        )),
    }
}

/// Python's `repr(float)`: the shortest digits that read back the same, in exponent form below
/// 1e-4 and from 1e16 up.
pub fn float_repr(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf" } else { "-inf" }.into();
    }
    if x == 0.0 {
        return if x.is_sign_negative() { "-0.0" } else { "0.0" }.into();
    }
    let shortest = format!("{x:e}");
    let len = shortest
        .split('e')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(char::is_ascii_digit)
        .count();
    // Of the shortest digit strings that read back, Python takes the nearest, ties to even.
    let nearest = format!("{x:.*e}", len.saturating_sub(1));
    let sci = if nearest.parse() == Ok(x) {
        nearest
    } else {
        shortest
    };
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let negative = mantissa.starts_with('-');
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let sign = if negative { "-" } else { "" };
    if !(-4..16).contains(&exp) {
        let (first, rest) = digits.split_at(1);
        let frac = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        let esign = if exp < 0 { '-' } else { '+' };
        return format!("{sign}{first}{frac}e{esign}{:02}", exp.abs());
    }
    if exp < 0 {
        let zeros = "0".repeat((-exp - 1) as usize);
        return format!("{sign}0.{zeros}{digits}");
    }
    let point = exp as usize + 1;
    if digits.len() <= point {
        format!("{sign}{digits}{}.0", "0".repeat(point - digits.len()))
    } else {
        format!("{sign}{}.{}", &digits[..point], &digits[point..])
    }
}

/// Python's `repr(str)`: single quotes unless the text holds `'` and no `"`, with escapes for
/// what `str.isprintable()` rejects.
pub fn str_repr(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for c in s.chars() {
        let cp = c as u32;
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if is_printable(c) => out.push(c),
            _ if cp < 0x100 => out.push_str(&format!("\\x{cp:02x}")),
            _ if cp < 0x10000 => out.push_str(&format!("\\u{cp:04x}")),
            _ => out.push_str(&format!("\\U{cp:08x}")),
        }
    }
    out.push(quote);
    out
}

fn is_printable(c: char) -> bool {
    let cp = c as u32;
    printable::NOT_PRINTABLE
        .binary_search_by(|&(lo, hi)| {
            if hi < cp {
                std::cmp::Ordering::Less
            } else if lo > cp {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_err()
}

/// `str(int(text))`.
fn int_str(text: &str) -> String {
    let text = text.trim();
    let (negative, digits) = match text.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let digits: String = digits.chars().filter(|&c| c != '_').collect();
    let digits = digits.trim_start_matches('0');
    match (digits.is_empty(), negative) {
        (true, _) => "0".into(),
        (false, true) => format!("-{digits}"),
        (false, false) => digits.into(),
    }
}

const MICROS_PER_DAY: i128 = 86_400_000_000;

/// `timedelta(days=d, seconds=s, microseconds=us)` normalized: seconds 0 to 86399, microseconds
/// 0 to 999999.
fn timedelta_parts(days: i64, seconds: i64, micros: i64) -> (i64, i64, i64) {
    let total =
        i128::from(days) * MICROS_PER_DAY + i128::from(seconds) * 1_000_000 + i128::from(micros);
    let rest = total.rem_euclid(MICROS_PER_DAY);
    (
        total.div_euclid(MICROS_PER_DAY) as i64,
        (rest / 1_000_000) as i64,
        (rest % 1_000_000) as i64,
    )
}

fn timedelta_str(days: i64, seconds: i64, micros: i64) -> String {
    let (days, seconds, micros) = timedelta_parts(days, seconds, micros);
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    let mut out = String::new();
    if days != 0 {
        let plural = if days.abs() != 1 { "s" } else { "" };
        out.push_str(&format!("{days} day{plural}, "));
    }
    out.push_str(&format!("{h}:{m:02}:{s:02}"));
    if micros != 0 {
        out.push_str(&format!(".{micros:06}"));
    }
    out
}

fn timedelta_repr(days: i64, seconds: i64, micros: i64) -> String {
    let (days, seconds, micros) = timedelta_parts(days, seconds, micros);
    let mut parts = Vec::new();
    if days != 0 {
        parts.push(format!("days={days}"));
    }
    if seconds != 0 {
        parts.push(format!("seconds={seconds}"));
    }
    if micros != 0 {
        parts.push(format!("microseconds={micros}"));
    }
    if parts.is_empty() {
        parts.push("0".into());
    }
    format!("datetime.timedelta({})", parts.join(", "))
}

/// A time of day read by `fromisoformat`: hour, minute, second, microsecond, and the UTC offset
/// in microseconds when it has one.
struct Clock {
    hms: [i64; 4],
    offset: Option<i64>,
}

/// `HH[:MM[:SS[.ffffff]]]` or `HH[MM[SS[.ffffff]]]`; fraction digits past six are dropped.
fn parse_hms(s: &str) -> Option<[i64; 4]> {
    let (main, frac) = match s.find(['.', ',']) {
        Some(p) => (&s[..p], Some(&s[p + 1..])),
        None => (s, None),
    };
    let parts: Vec<&str> = if main.contains(':') {
        main.split(':').collect()
    } else {
        (0..main.len())
            .step_by(2)
            .map(|i| main.get(i..i + 2).unwrap_or(""))
            .collect()
    };
    if parts.is_empty() || parts.len() > 3 || (frac.is_some() && parts.len() < 3) {
        return None;
    }
    let mut out = [0; 4];
    for (slot, part) in out.iter_mut().zip(&parts) {
        if part.len() != 2 || !part.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        *slot = part.parse().ok()?;
    }
    if let Some(frac) = frac {
        if frac.is_empty() || !frac.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        out[3] = format!("{:0<6}", &frac[..frac.len().min(6)]).parse().ok()?;
    }
    Some(out)
}

fn parse_clock(s: &str) -> Option<Clock> {
    let (time, zone) = match s.find(['+', '-', 'Z']) {
        Some(p) => (&s[..p], Some(&s[p..])),
        None => (s, None),
    };
    let offset = match zone {
        None => None,
        Some("Z") => Some(0),
        Some(z) => {
            let [h, m, s, us] = parse_hms(&z[1..])?;
            let sign = if z.starts_with('-') { -1 } else { 1 };
            Some(sign * (((h * 60 + m) * 60 + s) * 1_000_000 + us))
        }
    };
    Some(Clock {
        hms: parse_hms(time)?,
        offset,
    })
}

/// `YYYY-MM-DD` or `YYYYMMDD`, and the length it took.
fn parse_date(s: &str) -> Option<([i64; 3], usize)> {
    let num = |a: usize, b: usize| {
        s.get(a..b)
            .filter(|t| t.bytes().all(|c| c.is_ascii_digit()))
            .and_then(|t| t.parse().ok())
    };
    if s.as_bytes().get(4) == Some(&b'-') {
        (s.as_bytes().get(7) == Some(&b'-')).then_some(())?;
        Some(([num(0, 4)?, num(5, 7)?, num(8, 10)?], 10))
    } else {
        Some(([num(0, 4)?, num(4, 6)?, num(6, 8)?], 8))
    }
}

fn parse_datetime(s: &str) -> Option<([i64; 3], Clock)> {
    let (date, len) = parse_date(s)?;
    if s.len() == len {
        return Some((
            date,
            Clock {
                hms: [0; 4],
                offset: None,
            },
        ));
    }
    Some((date, parse_clock(s.get(len + 1..)?)?))
}

fn date_str([y, m, d]: [i64; 3]) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

/// `time.isoformat()`: microseconds when there are some, then the offset.
fn clock_str(clock: &Clock) -> String {
    let [h, m, s, us] = clock.hms;
    let mut out = format!("{h:02}:{m:02}:{s:02}");
    if us != 0 {
        out.push_str(&format!(".{us:06}"));
    }
    if let Some(off) = clock.offset {
        let sign = if off < 0 { '-' } else { '+' };
        let (secs, us) = (off.abs() / 1_000_000, off.abs() % 1_000_000);
        out.push_str(&format!("{sign}{:02}:{:02}", secs / 3600, secs / 60 % 60));
        if secs % 60 != 0 || us != 0 {
            out.push_str(&format!(":{:02}", secs % 60));
        }
        if us != 0 {
            out.push_str(&format!(".{us:06}"));
        }
    }
    out
}

/// The `repr` fields of a time: hour and minute, then the second and microsecond when set.
fn clock_fields(clock: &Clock) -> Vec<i64> {
    let [h, m, s, us] = clock.hms;
    match (s, us) {
        (_, 1..) => vec![h, m, s, us],
        (1.., 0) => vec![h, m, s],
        _ => vec![h, m],
    }
}

fn tzinfo_repr(clock: &Clock) -> String {
    match clock.offset {
        None => String::new(),
        Some(0) => ", tzinfo=datetime.timezone.utc".into(),
        Some(off) => format!(", tzinfo=datetime.timezone({})", timedelta_repr(0, 0, off)),
    }
}

fn join_ints(v: &[i64]) -> String {
    v.iter().map(i64::to_string).collect::<Vec<_>>().join(", ")
}

/// `str(Decimal(text))`: Python's scientific string, `None` for text it cannot read.
fn decimal_str(text: &str) -> Option<String> {
    let t = text.trim();
    let (sign, body) = match t.strip_prefix('-') {
        Some(b) => ("-", b),
        None => ("", t.strip_prefix('+').unwrap_or(t)),
    };
    let lower = body.to_ascii_lowercase().replace('_', "");
    if lower == "inf" || lower == "infinity" {
        return Some(format!("{sign}Infinity"));
    }
    for (prefix, name) in [("snan", "sNaN"), ("nan", "NaN")] {
        if let Some(payload) = lower.strip_prefix(prefix) {
            payload.bytes().all(|c| c.is_ascii_digit()).then_some(())?;
            return Some(format!("{sign}{name}{}", payload.trim_start_matches('0')));
        }
    }
    let (mantissa, exp) = match lower.split_once('e') {
        Some((m, e)) => (m, e.parse::<i64>().ok()?),
        None => (lower.as_str(), 0),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{int}{frac}");
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let coeff = match digits.trim_start_matches('0') {
        "" => "0",
        c => c,
    };
    let exp = exp - frac.len() as i64;
    let len = coeff.len() as i64;
    let left = exp + len;
    let dot = if exp <= 0 && left > -6 { left } else { 1 };
    let body = if dot <= 0 {
        format!("0.{}{coeff}", "0".repeat((-dot) as usize))
    } else if dot >= len {
        format!("{coeff}{}", "0".repeat((dot - len) as usize))
    } else {
        format!("{}.{}", &coeff[..dot as usize], &coeff[dot as usize..])
    };
    let exp = if left == dot {
        String::new()
    } else {
        format!("E{:+}", left - dot)
    };
    Some(format!("{sign}{body}{exp}"))
}

/// `Fraction(int(n), int(d))` in lowest terms, with the sign on the numerator.
fn fraction_parts(n: &str, d: &str) -> (String, String) {
    let (Ok(n), Ok(d)) = (int_str(n).parse::<i128>(), int_str(d).parse::<i128>()) else {
        return (int_str(n), int_str(d));
    };
    if d == 0 {
        return (n.to_string(), d.to_string());
    }
    let (mut a, mut b) = (n.unsigned_abs(), d.unsigned_abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let g = a as i128 * d.signum();
    ((n / g).to_string(), (d / g).to_string())
}

/// Python's `str(value)`.
pub fn py_str(v: &Py) -> String {
    match v {
        Py::Str(s) => s.clone(),
        Py::Float(x) => float_repr(*x),
        Py::DateTime(iso) => parse_datetime(iso)
            .map(|(date, clock)| format!("{} {}", date_str(date), clock_str(&clock)))
            .unwrap_or_else(|| iso.replacen('T', " ", 1)),
        Py::Date(iso) => parse_date(iso)
            .filter(|(_, len)| *len == iso.len())
            .map_or_else(|| iso.clone(), |(date, _)| date_str(date)),
        Py::Time(iso) => parse_clock(iso).map_or_else(|| iso.clone(), |c| clock_str(&c)),
        Py::Decimal(text) => decimal_str(text).unwrap_or_else(|| text.clone()),
        Py::TimeDelta(d, s, us) => timedelta_str(*d, *s, *us),
        Py::Fraction(n, d) => match fraction_parts(n, d) {
            (n, d) if d == "1" => n,
            (n, d) => format!("{n}/{d}"),
        },
        other => py_repr(other),
    }
}

/// Python's `repr(value)`.
pub fn py_repr(v: &Py) -> String {
    let join = |items: &[Py]| items.iter().map(py_repr).collect::<Vec<_>>().join(", ");
    match v {
        Py::None => "None".into(),
        Py::Bool(b) => if *b { "True" } else { "False" }.into(),
        Py::Int(s) => int_str(s),
        Py::Float(x) => float_repr(*x),
        Py::Str(s) => str_repr(s),
        Py::List(items) => format!("[{}]", join(items)),
        Py::Tuple(items) if items.len() == 1 => format!("({},)", py_repr(&items[0])),
        Py::Tuple(items) => format!("({})", join(items)),
        Py::Set(items) if items.is_empty() => "set()".into(),
        Py::Set(items) => format!("{{{}}}", join(items)),
        Py::Dict(pairs) => format!(
            "{{{}}}",
            pairs
                .iter()
                .map(|(k, v)| format!("{}: {}", py_repr(k), py_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Py::DateTime(iso) => match parse_datetime(iso) {
            Some((date, clock)) => {
                let mut fields = date.to_vec();
                fields.extend(clock_fields(&clock));
                format!(
                    "datetime.datetime({}{})",
                    join_ints(&fields),
                    tzinfo_repr(&clock)
                )
            }
            None => format!("datetime.datetime({iso})"),
        },
        Py::Date(iso) => match parse_date(iso) {
            Some((date, len)) if len == iso.len() => format!("datetime.date({})", join_ints(&date)),
            _ => format!("datetime.date({iso})"),
        },
        Py::Time(iso) => match parse_clock(iso) {
            Some(clock) => format!(
                "datetime.time({}{})",
                join_ints(&clock_fields(&clock)),
                tzinfo_repr(&clock)
            ),
            None => format!("datetime.time({iso})"),
        },
        Py::TimeDelta(d, s, us) => timedelta_repr(*d, *s, *us),
        Py::Decimal(text) => format!(
            "Decimal('{}')",
            decimal_str(text).unwrap_or_else(|| text.clone())
        ),
        Py::Fraction(n, d) => {
            let (n, d) = fraction_parts(n, d);
            format!("Fraction({n}, {d})")
        }
        Py::Object(_, attrs) => format!(
            "namespace({})",
            attrs
                .iter()
                .map(|(k, v)| format!("{k}={}", py_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Py::Other(name, text) => text.clone().unwrap_or_else(|| format!("<{name} object>")),
    }
}

/// A library error as Python raises it.
pub fn lib_err(e: python_humanize_rs::Error) -> String {
    raise(e.python_exception(), e)
}
