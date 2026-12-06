//! Python's string formatting with CPython's output and error messages: printf-style
//! `format % args`, `format(value, spec)` and `str.format`.

use crate::Error;
use crate::number::{BigInt, Number, Repr, decimal_str};

/// One argument of a `%` format.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Arg<'a> {
    Int(i128),
    Float(f64),
    #[allow(dead_code)]
    Str(&'a str),
    #[allow(dead_code)]
    Num(&'a Number),
}

/// One positional argument of `str.format`.
#[derive(Debug, Clone, Copy)]
pub(crate) enum FmtArg<'a> {
    Num(&'a Number),
    #[allow(dead_code)]
    Str(&'a str),
}

fn fail(exception: &'static str, message: impl Into<String>) -> Error {
    Error::InvalidFormat {
        exception,
        message: message.into(),
    }
}

fn value_error(message: impl Into<String>) -> Error {
    fail("ValueError", message)
}

fn type_error(message: impl Into<String>) -> Error {
    fail("TypeError", message)
}

fn int_too_large() -> Error {
    fail("OverflowError", "int too large to convert to float")
}

fn is_py_space(c: char) -> bool {
    matches!(c, '\t'..='\r' | '\x1c'..='\x20' | '\u{85}' | '\u{a0}' | '\u{1680}')
        || matches!(
            c,
            '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}'
        )
        || matches!(c, '\u{205f}' | '\u{3000}')
}

fn is_printable(c: char) -> bool {
    !(c.is_control()
        || (is_py_space(c) && c != ' ')
        || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}'..='\u{206f}')
        || matches!(c, '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e000}'..='\u{f8ff}'))
}

fn escape(c: char) -> String {
    match c as u32 {
        n if n < 0x100 => format!("\\x{n:02x}"),
        n if n < 0x10000 => format!("\\u{n:04x}"),
        n => format!("\\U{n:08x}"),
    }
}

/// Python's `repr(str)`.
pub(crate) fn str_repr(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if !is_printable(c) => out.push_str(&escape(c)),
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Python's `ascii()` of a `repr()`: non-ASCII characters escaped.
fn ascii(repr: &str) -> String {
    repr.chars()
        .map(|c| {
            if c.is_ascii() {
                c.to_string()
            } else {
                escape(c)
            }
        })
        .collect()
}

/// Python's `repr()` of a number.
fn number_repr(n: &Number) -> String {
    match &n.0 {
        Repr::Decimal { .. } => format!("Decimal('{n}')"),
        Repr::Fraction { num, den } => format!("Fraction({num}, {den})"),
        _ => n.to_string(),
    }
}

/// Python's `repr(float)`.
pub(crate) fn float_repr(x: f64) -> String {
    let body = float_body(x, 'r', 0, false, true);
    if x.is_sign_negative() && !x.is_nan() {
        format!("-{body}")
    } else {
        body
    }
}

/// Python's `float(text)` for text without non-ASCII digits.
pub(crate) fn parse_float(text: &str) -> Result<f64, Error> {
    let error = || {
        value_error(format!(
            "could not convert string to float: {}",
            str_repr(text)
        ))
    };
    let s = text.trim_matches(is_py_space);
    let mut clean = String::with_capacity(s.len());
    let mut prev = '\0';
    for c in s.chars() {
        if c == '_' {
            if !prev.is_ascii_digit() {
                return Err(error());
            }
        } else {
            if prev == '_' && !c.is_ascii_digit() {
                return Err(error());
            }
            clean.push(c);
        }
        prev = c;
    }
    if prev == '_' || !clean.is_ascii() {
        return Err(error());
    }
    clean.parse().map_err(|_| error())
}

/// The significant digits of `a >= 0` (at most `count`, else the shortest that read back) and
/// the position of the decimal point, trailing zeros removed.
fn sig_digits(a: f64, count: Option<usize>) -> (String, i64) {
    let sci = match count {
        Some(n) => format!("{:.*e}", n.saturating_sub(1), a),
        None => {
            let shortest = format!("{a:e}");
            let n = shortest
                .split('e')
                .next()
                .unwrap_or("")
                .replace('.', "")
                .len();
            // Of two shortest strings equally near `a`, Python's repr takes the even digit.
            let nearest = format!("{:.*e}", n.saturating_sub(1), a);
            if nearest.parse() == Ok(a) {
                nearest
            } else {
                shortest
            }
        }
    };
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let mut digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }
    (digits, exp.parse::<i64>().unwrap_or(0) + 1)
}

/// CPython's `format_float_short` layout of `digits` with the point after `decpt` of them.
fn layout(
    digits: &str,
    mut decpt: i64,
    code: char,
    precision: i64,
    alt: bool,
    dot0: bool,
) -> String {
    let len = digits.len() as i64;
    let (use_exp, mut end) = match code {
        'e' => (true, precision),
        'g' => (
            decpt <= -4 || decpt > if dot0 { precision - 1 } else { precision },
            if alt { precision } else { len },
        ),
        _ => (decpt <= -4 || decpt > 16, len),
    };
    let mut exp = 0;
    if use_exp {
        exp = decpt - 1;
        decpt = 1;
    }
    let start = if decpt <= 0 { decpt - 1 } else { 0 };
    end = if !use_exp && dot0 {
        end.max(decpt + 1)
    } else {
        end.max(decpt)
    };
    let zeros = |n: i64| "0".repeat(n.max(0) as usize);
    let mut s = String::new();
    if decpt <= 0 {
        s += &zeros(decpt - start);
        s.push('.');
        s += &zeros(-decpt);
    } else {
        s += &zeros(-start);
    }
    if 0 < decpt && decpt <= len {
        s += &digits[..decpt as usize];
        s.push('.');
        s += &digits[decpt as usize..];
    } else {
        s += digits;
    }
    if len < decpt {
        s += &zeros(decpt - len);
        s.push('.');
        s += &zeros(end - decpt);
    } else {
        s += &zeros(end - len);
    }
    if s.ends_with('.') && !alt {
        s.pop();
    }
    if use_exp {
        let sign = if exp < 0 { '-' } else { '+' };
        s += &format!("e{sign}{:02}", exp.abs());
    }
    s
}

/// CPython's `PyOS_double_to_string` without the sign, for `code` `e`, `f`, `g` or `r`
/// (lower case): `alt` is the `#` flag, `dot0` adds `.0` to whole numbers.
pub(crate) fn float_body(x: f64, code: char, precision: usize, alt: bool, dot0: bool) -> String {
    let a = x.abs();
    if a.is_nan() {
        return "nan".into();
    }
    if a.is_infinite() {
        return "inf".into();
    }
    match code {
        'f' => {
            let mut s = format!("{a:.precision$}");
            if alt && precision == 0 {
                s.push('.');
            }
            s
        }
        'e' => {
            let (digits, decpt) = sig_digits(a, Some(precision + 1));
            layout(&digits, decpt, 'e', precision as i64 + 1, alt, dot0)
        }
        'g' => {
            let p = precision.max(1);
            let (digits, decpt) = sig_digits(a, Some(p));
            layout(&digits, decpt, 'g', p as i64, alt, dot0)
        }
        _ => {
            let (digits, decpt) = sig_digits(a, None);
            layout(&digits, decpt, 'r', 0, alt, dot0)
        }
    }
}

fn arg_type(a: &Arg<'_>) -> &'static str {
    match a {
        Arg::Int(_) => "int",
        Arg::Float(_) => "float",
        Arg::Str(_) => "str",
        Arg::Num(n) => n.type_name(),
    }
}

fn arg_float(a: &Arg<'_>) -> Result<f64, Error> {
    match a {
        Arg::Int(i) => Ok(*i as f64),
        Arg::Float(x) => Ok(*x),
        Arg::Num(n) => {
            let x = n.to_f64();
            if x.is_infinite() && matches!(n.0, Repr::Int(_)) {
                return Err(int_too_large());
            }
            Ok(x)
        }
        Arg::Str(_) => Err(type_error("must be real number, not str")),
    }
}

/// `int(arg)` for `%d`; `exact` is `%o`/`%x`/`%X`, which take integers only.
fn arg_int(a: &Arg<'_>, conv: char, exact: bool) -> Result<BigInt, Error> {
    let wrong = || {
        let what = if exact { "an integer" } else { "a real number" };
        type_error(format!(
            "%{conv} format: {what} is required, not {}",
            arg_type(a)
        ))
    };
    let float_int = |x: f64| {
        if x.is_nan() {
            Err(value_error("cannot convert float NaN to integer"))
        } else if x.is_infinite() {
            Err(fail(
                "OverflowError",
                "cannot convert float infinity to integer",
            ))
        } else {
            Ok(BigInt::from_f64(x))
        }
    };
    match a {
        Arg::Int(i) => Ok(BigInt::from_i128(*i)),
        Arg::Str(_) => Err(wrong()),
        _ if exact => match a {
            Arg::Num(Number(Repr::Int(i))) => Ok(i.clone()),
            _ => Err(wrong()),
        },
        Arg::Float(x) => float_int(*x),
        Arg::Num(n) => match &n.0 {
            Repr::Float(x) => float_int(*x),
            _ => n.trunc_int().ok_or_else(wrong),
        },
    }
}

/// CPython's `_PyUnicode_FormatLong`.
fn format_long(i: &BigInt, alt: bool, prec: Option<usize>, conv: char) -> String {
    let (digits, prefix) = match conv {
        'o' => (i.to_radix_pow2(3), "0o"),
        'x' | 'X' => (i.to_radix_pow2(4), "0x"),
        _ => (i.abs().to_string(), ""),
    };
    let prefix = if alt { prefix } else { "" };
    let pad = prec.unwrap_or(0).saturating_sub(digits.len());
    let sign = if i.is_negative() { "-" } else { "" };
    let s = format!("{sign}{prefix}{}{digits}", "0".repeat(pad));
    if conv == 'X' { s.to_uppercase() } else { s }
}

#[derive(Default)]
struct Flags {
    ljust: bool,
    sign: bool,
    blank: bool,
    alt: bool,
    zero: bool,
}

/// CPython's `unicode_format_arg_output`: sign, `0x` prefix and padding.
fn pad_output(s: &str, f: &Flags, numeric: bool, conv: char, width: Option<usize>) -> String {
    let fill = if numeric && f.zero { '0' } else { ' ' };
    let mut chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut sign = None;
    if numeric {
        match chars.first() {
            Some(&c @ ('-' | '+')) => {
                sign = Some(c);
                chars.remove(0);
            }
            _ if f.sign => sign = Some('+'),
            _ if f.blank => sign = Some(' '),
            _ => {}
        }
    }
    let mut width = width.unwrap_or(0).max(chars.len());
    if let Some(c) = sign {
        if fill != ' ' {
            out.push(c);
        }
        if width > chars.len() {
            width -= 1;
        }
    }
    let prefix = f.alt && matches!(conv, 'x' | 'X' | 'o');
    let mut prefix_text = String::new();
    if prefix {
        prefix_text = chars.drain(..2).collect();
        if fill != ' ' {
            out.push_str(&prefix_text);
        }
        width = width.saturating_sub(2);
    }
    if width > chars.len() && !f.ljust {
        out.extend(std::iter::repeat_n(fill, width - chars.len()));
        width = chars.len();
    }
    if fill == ' ' {
        if let Some(c) = sign {
            out.push(c);
        }
        if prefix {
            out.push_str(&prefix_text);
        }
    }
    out.extend(chars.iter());
    if width > chars.len() {
        out.extend(std::iter::repeat_n(' ', width - chars.len()));
    }
    out
}

/// `format % args`, with Python's rules and errors (`args` is the tuple; a single value is a
/// tuple of one).
pub(crate) fn percent(format: &str, args: &[Arg<'_>]) -> Result<String, Error> {
    let chars: Vec<char> = format.chars().collect();
    let mut out = String::new();
    let mut pos = 0;
    let mut argi = 0;
    let next_arg = |argi: &mut usize| {
        let a = args
            .get(*argi)
            .copied()
            .ok_or_else(|| type_error("not enough arguments for format string"));
        *argi += 1;
        a
    };
    while pos < chars.len() {
        if chars[pos] != '%' {
            out.push(chars[pos]);
            pos += 1;
            continue;
        }
        pos += 1;
        if chars.get(pos) == Some(&'%') {
            out.push('%');
            pos += 1;
            continue;
        }
        if chars.get(pos) == Some(&'(') {
            return Err(type_error("format requires a mapping"));
        }
        let read = |pos: &mut usize| {
            let c = chars.get(*pos).copied();
            if c.is_some() {
                *pos += 1;
            }
            c
        };
        let mut f = Flags::default();
        let mut ch;
        loop {
            ch = read(&mut pos);
            match ch {
                Some('-') => f.ljust = true,
                Some('+') => f.sign = true,
                Some(' ') => f.blank = true,
                Some('#') => f.alt = true,
                Some('0') => f.zero = true,
                _ => break,
            }
        }
        let mut width = None;
        if ch == Some('*') {
            let Arg::Int(w) = next_arg(&mut argi)? else {
                return Err(type_error("* wants int"));
            };
            if w < 0 {
                f.ljust = true;
            }
            width = Some(w.unsigned_abs() as usize);
            ch = read(&mut pos);
        } else if let Some(d) = ch.and_then(|c| c.to_digit(10)) {
            let mut w = d as usize;
            loop {
                ch = read(&mut pos);
                let Some(d) = ch.and_then(|c| c.to_digit(10)) else {
                    break;
                };
                w = w
                    .checked_mul(10)
                    .and_then(|w| w.checked_add(d as usize))
                    .ok_or_else(|| value_error("width too big"))?;
            }
            width = Some(w);
        }
        let mut prec = None;
        if ch == Some('.') {
            prec = Some(0);
            ch = read(&mut pos);
            if ch == Some('*') {
                let Arg::Int(p) = next_arg(&mut argi)? else {
                    return Err(type_error("* wants int"));
                };
                prec = Some(p.max(0) as usize);
                ch = read(&mut pos);
            } else if let Some(d) = ch.and_then(|c| c.to_digit(10)) {
                let mut p = d as usize;
                loop {
                    ch = read(&mut pos);
                    let Some(d) = ch.and_then(|c| c.to_digit(10)) else {
                        break;
                    };
                    p = p * 10 + d as usize;
                    if p > i32::MAX as usize {
                        return Err(value_error("precision too big"));
                    }
                }
                prec = Some(p);
            }
        }
        if matches!(ch, Some('h' | 'l' | 'L')) {
            ch = read(&mut pos);
        }
        let Some(conv) = ch else {
            return Err(value_error("incomplete format"));
        };
        let arg = next_arg(&mut argi)?;
        let (text, numeric) = match conv {
            's' | 'r' | 'a' => {
                let text = match (conv, arg) {
                    ('s', Arg::Str(s)) => s.to_string(),
                    (_, Arg::Int(i)) => i.to_string(),
                    (_, Arg::Float(x)) => float_repr(x),
                    ('s', Arg::Num(n)) => n.to_string(),
                    (_, Arg::Num(n)) => number_repr(n),
                    (_, Arg::Str(s)) => str_repr(s),
                };
                let text = if conv == 'a' { ascii(&text) } else { text };
                match prec {
                    Some(p) => (text.chars().take(p).collect(), false),
                    None => (text, false),
                }
            }
            'i' | 'd' | 'u' | 'o' | 'x' | 'X' => {
                let i = arg_int(&arg, conv, matches!(conv, 'o' | 'x' | 'X'))?;
                (format_long(&i, f.alt, prec, conv), true)
            }
            'e' | 'E' | 'f' | 'F' | 'g' | 'G' => {
                let x = arg_float(&arg)?;
                let lower = conv.to_ascii_lowercase();
                let mut body = float_body(x, lower, prec.unwrap_or(6), f.alt, false);
                if conv.is_ascii_uppercase() {
                    body = body.to_ascii_uppercase();
                }
                let sign = if x.is_sign_negative() && !x.is_nan() {
                    "-"
                } else {
                    ""
                };
                (format!("{sign}{body}"), true)
            }
            'c' => {
                let c = match arg {
                    Arg::Str(s) if s.chars().count() == 1 => s.to_string(),
                    Arg::Int(i) => {
                        if !(0..=0x10ffff).contains(&i) {
                            return Err(fail("OverflowError", "%c arg not in range(0x110000)"));
                        }
                        char::from_u32(i as u32).unwrap_or('\u{fffd}').to_string()
                    }
                    _ => return Err(type_error("%c requires int or char")),
                };
                (c, false)
            }
            c => {
                let shown = if (' '..='~').contains(&c) { c } else { '?' };
                return Err(value_error(format!(
                    "unsupported format character '{shown}' (0x{:x}) at index {}",
                    c as u32,
                    pos - 1
                )));
            }
        };
        out.push_str(&pad_output(&text, &f, numeric, conv, width));
    }
    if argi < args.len() {
        return Err(type_error(
            "not all arguments converted during string formatting",
        ));
    }
    Ok(out)
}

/// A parsed format specification (`[[fill]align][sign][z][#][0][width][,|_][.precision][type]`).
struct Spec {
    fill: char,
    align: char,
    sign: Option<char>,
    no_neg_0: bool,
    alt: bool,
    width: i64,
    grouping: Option<char>,
    group: usize,
    precision: Option<usize>,
    ty: Option<char>,
}

fn unknown_code(c: char, type_name: &str) -> Error {
    if c > ' ' && (c as u32) < 128 {
        value_error(format!(
            "Unknown format code '{c}' for object of type '{type_name}'"
        ))
    } else {
        value_error(format!(
            "Unknown format code '\\x{:x}' for object of type '{type_name}'",
            c as u32
        ))
    }
}

/// CPython's `parse_internal_render_format_spec`.
fn parse_spec(
    spec: &str,
    type_name: &str,
    default_type: Option<char>,
    default_align: char,
) -> Result<Spec, Error> {
    let c: Vec<char> = spec.chars().collect();
    let end = c.len();
    let mut pos = 0;
    let is_align = |ch: char| matches!(ch, '<' | '>' | '=' | '^');
    let mut s = Spec {
        fill: ' ',
        align: default_align,
        sign: None,
        no_neg_0: false,
        alt: false,
        width: -1,
        grouping: None,
        group: 3,
        precision: None,
        ty: default_type,
    };
    let mut fill_given = false;
    let mut align_given = false;
    if end >= 2 && is_align(c[1]) {
        s.align = c[1];
        s.fill = c[0];
        fill_given = true;
        align_given = true;
        pos = 2;
    } else if end >= 1 && is_align(c[0]) {
        s.align = c[0];
        align_given = true;
        pos = 1;
    }
    if pos < end && matches!(c[pos], '+' | '-' | ' ') {
        s.sign = Some(c[pos]);
        pos += 1;
    }
    if pos < end && c[pos] == 'z' {
        s.no_neg_0 = true;
        pos += 1;
    }
    if pos < end && c[pos] == '#' {
        s.alt = true;
        pos += 1;
    }
    if !fill_given && pos < end && c[pos] == '0' {
        s.fill = '0';
        if !align_given && default_align == '>' {
            s.align = '=';
        }
        pos += 1;
    }
    let integer = |pos: &mut usize| -> Result<Option<usize>, Error> {
        let mut v: Option<usize> = None;
        while *pos < end {
            let Some(d) = c[*pos].to_digit(10) else {
                break;
            };
            v = Some(
                v.unwrap_or(0)
                    .checked_mul(10)
                    .and_then(|v| v.checked_add(d as usize))
                    .filter(|&v| v <= isize::MAX as usize)
                    .ok_or_else(|| value_error("Too many decimal digits in format string"))?,
            );
            *pos += 1;
        }
        Ok(v)
    };
    if let Some(w) = integer(&mut pos)? {
        s.width = w as i64;
    }
    let both = || value_error("Cannot specify both ',' and '_'.");
    if pos < end && c[pos] == ',' {
        s.grouping = Some(',');
        pos += 1;
    }
    if pos < end && c[pos] == '_' {
        if s.grouping.is_some() {
            return Err(both());
        }
        s.grouping = Some('_');
        pos += 1;
    }
    if pos < end && c[pos] == ',' && s.grouping == Some('_') {
        return Err(both());
    }
    if pos < end && c[pos] == '.' {
        pos += 1;
        s.precision = integer(&mut pos)?;
        if s.precision.is_none() {
            return Err(value_error("Format specifier missing precision"));
        }
    }
    if end - pos > 1 {
        return Err(value_error(format!(
            "Invalid format specifier '{spec}' for object of type '{type_name}'"
        )));
    }
    if end - pos == 1 {
        s.ty = Some(c[pos]);
    }
    if let Some(sep) = s.grouping {
        match s.ty {
            None | Some('d' | 'e' | 'f' | 'g' | 'E' | 'G' | '%' | 'F') => {}
            Some('b' | 'o' | 'x' | 'X') if sep == '_' => s.group = 4,
            Some(t) => {
                return Err(value_error(if t > ' ' && (t as u32) < 128 {
                    format!("Cannot specify '{sep}' with '{t}'.")
                } else {
                    format!("Cannot specify '{sep}' with '\\x{:x}'.", t as u32)
                }));
            }
        }
    }
    Ok(s)
}

/// CPython's `_PyUnicode_InsertThousandsGrouping`, zero-padding to `min_width`.
fn group_digits(digits: &str, mut min_width: i64, sep: Option<char>, group: usize) -> String {
    let mut remaining = digits.len() as i64;
    let Some(sep) = sep else {
        let l = remaining.max(min_width).max(1);
        return format!("{}{digits}", "0".repeat((l - remaining) as usize));
    };
    let mut end = digits.len();
    let mut pieces = Vec::new();
    let mut use_sep = false;
    loop {
        let l = (group as i64).min(remaining.max(min_width).max(1));
        let zeros = (l - remaining).max(0) as usize;
        let n = remaining.min(l).max(0) as usize;
        let mut piece = format!("{}{}", "0".repeat(zeros), &digits[end - n..end]);
        if use_sep {
            piece.push(sep);
        }
        pieces.push(piece);
        end -= n;
        use_sep = true;
        remaining -= n as i64;
        min_width -= l;
        if remaining <= 0 && min_width <= 0 {
            break;
        }
        min_width -= 1;
    }
    pieces.reverse();
    pieces.concat()
}

/// CPython's `calc_number_widths` and `fill_number`: sign, prefix, padding and grouping around
/// an unsigned number `body` (digits, then an optional `.` and the remainder).
fn fill_number(neg: bool, prefix: &str, body: &str, s: &Spec) -> String {
    let n_digits = body.bytes().take_while(u8::is_ascii_digit).count();
    fill_digits(neg, prefix, body, n_digits, s)
}

/// [`fill_number`] with the first `n_digits` bytes of `body` as its digits.
fn fill_digits(neg: bool, prefix: &str, body: &str, n_digits: usize, s: &Spec) -> String {
    let sign = match (s.sign, neg) {
        (_, true) => "-",
        (Some('+'), false) => "+",
        (Some(' '), false) => " ",
        _ => "",
    };
    let (digits, rest) = body.split_at(n_digits);
    let (decimal, remainder) = match rest.strip_prefix('.') {
        Some(r) => (".", r),
        None => ("", rest),
    };
    let non_digit = (sign.len() + prefix.len() + decimal.len() + remainder.chars().count()) as i64;
    let min_width = if s.fill == '0' && s.align == '=' {
        s.width - non_digit
    } else {
        0
    };
    let grouped = if n_digits == 0 {
        String::new()
    } else {
        group_digits(digits, min_width, s.grouping, s.group)
    };
    let padding = (s.width - non_digit - grouped.chars().count() as i64).max(0) as usize;
    let (l, mid, r) = match s.align {
        '<' => (0, 0, padding),
        '^' => (padding / 2, 0, padding - padding / 2),
        '=' => (0, padding, 0),
        _ => (padding, 0, 0),
    };
    let fill = |n: usize| s.fill.to_string().repeat(n);
    format!(
        "{}{sign}{prefix}{}{grouped}{decimal}{remainder}{}",
        fill(l),
        fill(mid),
        fill(r)
    )
}

/// Pads `body` (already signed) to the width, for the formats that group digits themselves.
fn pad_plain(body: &str, s: &Spec, sign: &str) -> String {
    let padding = (s.width - (sign.chars().count() + body.chars().count()) as i64).max(0) as usize;
    let fill = |n: usize| s.fill.to_string().repeat(n);
    match s.align {
        '<' => format!("{sign}{body}{}", fill(padding)),
        '^' => format!(
            "{}{sign}{body}{}",
            fill(padding / 2),
            fill(padding - padding / 2)
        ),
        '=' => format!("{sign}{}{body}", fill(padding)),
        _ => format!("{}{sign}{body}", fill(padding)),
    }
}

fn format_int(i: &BigInt, s: &Spec) -> Result<String, Error> {
    if s.precision.is_some() {
        return Err(value_error(
            "Precision not allowed in integer format specifier",
        ));
    }
    if s.no_neg_0 {
        return Err(value_error(
            "Negative zero coercion (z) not allowed in integer format specifier",
        ));
    }
    let ty = s.ty.unwrap_or('d');
    if ty == 'c' {
        if s.sign.is_some() {
            return Err(value_error(
                "Sign not allowed with integer format specifier 'c'",
            ));
        }
        if s.alt {
            return Err(value_error(
                "Alternate form (#) not allowed with integer format specifier 'c'",
            ));
        }
        let c = i
            .to_i128()
            .filter(|c| i64::try_from(*c).is_ok())
            .ok_or_else(|| fail("OverflowError", "Python int too large to convert to C long"))?;
        if !(0..=0x10ffff).contains(&c) {
            return Err(fail("OverflowError", "%c arg not in range(0x110000)"));
        }
        let c = char::from_u32(c as u32).unwrap_or('\u{fffd}').to_string();
        return Ok(fill_number(false, "", &c, s));
    }
    let (digits, prefix) = match ty {
        'b' => (i.to_radix_pow2(1), "0b"),
        'o' => (i.to_radix_pow2(3), "0o"),
        'x' => (i.to_radix_pow2(4), "0x"),
        'X' => (i.to_radix_pow2(4).to_uppercase(), "0X"),
        _ => (i.abs().to_string(), ""),
    };
    let prefix = if s.alt { prefix } else { "" };
    Ok(fill_digits(
        i.is_negative(),
        prefix,
        &digits,
        digits.len(),
        s,
    ))
}

fn format_float(x: f64, s: &Spec) -> Result<String, Error> {
    let mut dot0 = false;
    let mut default_precision = 6;
    let mut code = match s.ty {
        None => {
            dot0 = true;
            default_precision = 0;
            'r'
        }
        Some('n') => 'g',
        Some(c) => c,
    };
    let (x, pct) = if code == '%' {
        code = 'f';
        (x * 100.0, true)
    } else {
        (x, false)
    };
    let precision = match s.precision {
        None => default_precision,
        Some(p) => {
            if code == 'r' {
                code = 'g';
            }
            p
        }
    };
    let mut body = float_body(x, code.to_ascii_lowercase(), precision, s.alt, dot0);
    if code.is_ascii_uppercase() {
        body = body.to_ascii_uppercase();
    }
    let mut neg = x.is_sign_negative() && !x.is_nan();
    if neg && s.no_neg_0 {
        let mantissa = body.split(['e', 'E']).next().unwrap_or("");
        if mantissa.bytes().all(|b| b == b'0' || b == b'.') {
            neg = false;
        }
    }
    if pct {
        body.push('%');
    }
    Ok(fill_number(neg, "", &body, s))
}

/// `digits` (a nonnegative integer) with the decimal point `dotplace` digits from the left.
fn place_point(digits: &str, dotplace: i64) -> String {
    let len = digits.len() as i64;
    if dotplace <= 0 {
        format!("0.{}{digits}", "0".repeat((-dotplace) as usize))
    } else if dotplace >= len {
        format!("{digits}{}", "0".repeat((dotplace - len) as usize))
    } else {
        let (a, b) = digits.split_at(dotplace as usize);
        format!("{a}.{b}")
    }
}

/// `num / den` (`num >= 0`, `den > 0`) rounded half-even to `precision` decimals.
fn round_fixed(num: &BigInt, den: &BigInt, precision: usize) -> String {
    let scaled = num.mul(&BigInt::pow10(precision as u32));
    let (mut q, r) = scaled.divmod_floor(den);
    let twice = r.add(&r);
    let odd = q.rem_floor(2) == 1;
    if twice > *den || (twice == *den && odd) {
        q = q.add(&BigInt::one());
    }
    let digits = q.to_string();
    let digits = format!(
        "{}{digits}",
        "0".repeat((precision + 1).saturating_sub(digits.len()))
    );
    place_point(&digits, (digits.len() - precision) as i64)
}

fn format_decimal(
    value: &Number,
    neg: bool,
    coeff: &BigInt,
    exp: i32,
    s: &Spec,
) -> Result<String, Error> {
    let body = match (s.ty, s.precision) {
        (None, None) => decimal_str(false, coeff, exp),
        (Some(ty @ ('f' | 'F' | '%')), precision) => {
            let exp = if ty == '%' { exp + 2 } else { exp };
            let exp = if coeff.is_zero() && exp > 0 { 0 } else { exp };
            let mut body = match precision {
                Some(p) => {
                    let (num, den) = if exp >= 0 {
                        (coeff.mul(&BigInt::pow10(exp as u32)), BigInt::one())
                    } else {
                        (coeff.clone(), BigInt::pow10(exp.unsigned_abs()))
                    };
                    round_fixed(&num, &den, p)
                }
                None => {
                    let digits = coeff.to_string();
                    place_point(&digits, i64::from(exp) + digits.len() as i64)
                }
            };
            if s.alt && !body.contains('.') {
                body.push('.');
            }
            if ty == '%' {
                body.push('%');
            }
            body
        }
        _ => return format_float(value.to_f64(), s),
    };
    let zero = body.bytes().all(|b| matches!(b, b'0' | b'.' | b'%'));
    Ok(fill_number(neg && !(s.no_neg_0 && zero), "", &body, s))
}

fn format_fraction(
    value: &Number,
    num: &BigInt,
    den: &BigInt,
    s: &Spec,
    spec: &str,
) -> Result<String, Error> {
    match s.ty {
        None if s.precision.is_none() => {
            let group = |i: &BigInt| {
                let digits = i.abs().to_string();
                group_digits(&digits, 0, s.grouping, 3)
            };
            let body = if *den != BigInt::one() || s.alt {
                format!("{}/{}", group(num), group(den))
            } else {
                group(num)
            };
            let sign = match s.sign {
                _ if num.is_negative() => "-",
                Some('+') => "+",
                Some(' ') => " ",
                _ => "",
            };
            Ok(pad_plain(&body, s, sign))
        }
        Some(ty @ ('f' | 'F' | '%')) => {
            let n = if ty == '%' {
                num.abs().mul(&BigInt::from_i128(100))
            } else {
                num.abs()
            };
            let mut body = round_fixed(&n, den, s.precision.unwrap_or(6));
            if s.alt && !body.contains('.') {
                body.push('.');
            }
            if ty == '%' {
                body.push('%');
            }
            Ok(fill_number(num.is_negative(), "", &body, s))
        }
        None => Err(value_error(format!(
            "Invalid format specifier '{spec}' for object of type 'Fraction'"
        ))),
        _ => format_float(value.to_f64(), s),
    }
}

/// Python's `format(value, spec)` for a number.
pub(crate) fn format_value(value: &Number, spec: &str) -> Result<String, Error> {
    if spec.is_empty() {
        return Ok(value.to_string());
    }
    match &value.0 {
        Repr::Int(i) => {
            let s = parse_spec(spec, "int", Some('d'), '>')?;
            match s.ty.unwrap_or('d') {
                'b' | 'c' | 'd' | 'o' | 'x' | 'X' | 'n' => format_int(i, &s),
                'e' | 'E' | 'f' | 'F' | 'g' | 'G' | '%' => {
                    let x = i.to_f64();
                    if x.is_infinite() {
                        return Err(int_too_large());
                    }
                    format_float(x, &s)
                }
                c => Err(unknown_code(c, "int")),
            }
        }
        Repr::Float(x) => {
            let s = parse_spec(spec, "float", None, '>')?;
            match s.ty {
                None | Some('e' | 'E' | 'f' | 'F' | 'g' | 'G' | 'n' | '%') => format_float(*x, &s),
                Some(c) => Err(unknown_code(c, "float")),
            }
        }
        Repr::Decimal { neg, coeff, exp } => {
            let s = parse_spec(spec, "Decimal", None, '>')?;
            format_decimal(value, *neg, coeff, *exp, &s)
        }
        Repr::Fraction { num, den } => {
            let s = parse_spec(spec, "Fraction", None, '>')?;
            format_fraction(value, num, den, &s, spec)
        }
    }
}

/// Python's `format(text, spec)`.
fn format_string(text: &str, spec: &str) -> Result<String, Error> {
    if spec.is_empty() {
        return Ok(text.into());
    }
    let s = parse_spec(spec, "str", Some('s'), '<')?;
    let ty = s.ty.unwrap_or('s');
    if ty != 's' {
        return Err(unknown_code(ty, "str"));
    }
    match s.sign {
        Some(' ') => return Err(value_error("Space not allowed in string format specifier")),
        Some(_) => return Err(value_error("Sign not allowed in string format specifier")),
        None => {}
    }
    if s.no_neg_0 {
        return Err(value_error(
            "Negative zero coercion (z) not allowed in string format specifier",
        ));
    }
    if s.alt {
        return Err(value_error(
            "Alternate form (#) not allowed in string format specifier",
        ));
    }
    if s.align == '=' {
        return Err(value_error(
            "'=' alignment not allowed in string format specifier",
        ));
    }
    let body: String = match s.precision {
        Some(p) => text.chars().take(p).collect(),
        None => text.into(),
    };
    Ok(pad_plain(&body, &s, ""))
}

#[derive(Clone)]
enum Field {
    Num(Number),
    Str(String),
}

#[derive(PartialEq)]
enum AutoState {
    Init,
    Auto,
    Manual,
}

struct AutoNumber {
    state: AutoState,
    next: usize,
}

/// `format.format(*args)`, with Python's rules and errors.
pub(crate) fn str_format(format: &str, args: &[FmtArg<'_>]) -> Result<String, Error> {
    let mut auto = AutoNumber {
        state: AutoState::Init,
        next: 0,
    };
    build_string(format, args, 2, &mut auto)
}

struct ParsedField {
    name: String,
    conversion: Option<char>,
    spec: String,
    expand: bool,
}

/// CPython's `parse_field`, from just after the `{`.
fn parse_field(c: &[char], pos: &mut usize) -> Result<ParsedField, Error> {
    let start = *pos;
    let mut last = '\0';
    while *pos < c.len() {
        last = c[*pos];
        *pos += 1;
        match last {
            '{' => return Err(value_error("unexpected '{' in field name")),
            '[' => {
                while *pos < c.len() && c[*pos] != ']' {
                    *pos += 1;
                }
                continue;
            }
            '}' | ':' | '!' => break,
            _ => continue,
        }
    }
    let name: String = c[start..*pos - 1].iter().collect();
    let mut field = ParsedField {
        name,
        conversion: None,
        spec: String::new(),
        expand: false,
    };
    if last == '!' || last == ':' {
        if last == '!' {
            if *pos >= c.len() {
                return Err(value_error(
                    "end of string while looking for conversion specifier",
                ));
            }
            field.conversion = Some(c[*pos]);
            *pos += 1;
            if *pos < c.len() {
                let next = c[*pos];
                *pos += 1;
                if next == '}' {
                    return Ok(field);
                }
                if next != ':' {
                    return Err(value_error("expected ':' after conversion specifier"));
                }
            }
        }
        let spec_start = *pos;
        let mut count = 1;
        while *pos < c.len() {
            let ch = c[*pos];
            *pos += 1;
            match ch {
                '{' => {
                    field.expand = true;
                    count += 1;
                }
                '}' => {
                    count -= 1;
                    if count == 0 {
                        field.spec = c[spec_start..*pos - 1].iter().collect();
                        return Ok(field);
                    }
                }
                _ => {}
            }
        }
        return Err(value_error("unmatched '{' in format spec"));
    }
    if last != '}' {
        return Err(value_error("expected '}' before end of string"));
    }
    Ok(field)
}

fn field_type(f: &Field) -> &'static str {
    match f {
        Field::Num(n) => n.type_name(),
        Field::Str(_) => "str",
    }
}

/// CPython's `get_field_object`.
fn get_field(name: &str, args: &[FmtArg<'_>], auto: &mut AutoNumber) -> Result<Field, Error> {
    let split = name.find(['.', '[']).unwrap_or(name.len());
    let (first, rest) = name.split_at(split);
    let index = if !first.is_empty() && first.chars().all(|c| c.is_ascii_digit()) {
        Some(
            first
                .parse::<usize>()
                .ok()
                .filter(|&i| i <= isize::MAX as usize)
                .ok_or_else(|| value_error("Too many decimal digits in format string"))?,
        )
    } else {
        None
    };
    let empty = first.is_empty();
    let index = if empty || index.is_some() {
        if auto.state == AutoState::Init {
            auto.state = if empty {
                AutoState::Auto
            } else {
                AutoState::Manual
            };
        }
        if auto.state == AutoState::Manual && empty {
            return Err(value_error(
                "cannot switch from manual field specification to automatic field numbering",
            ));
        }
        if auto.state == AutoState::Auto && !empty {
            return Err(value_error(
                "cannot switch from automatic field numbering to manual field specification",
            ));
        }
        if empty {
            auto.next += 1;
            auto.next - 1
        } else {
            index.unwrap_or(0)
        }
    } else {
        return Err(fail("KeyError", str_repr(first)));
    };
    let field = match args.get(index) {
        Some(FmtArg::Num(n)) => Field::Num((*n).clone()),
        Some(FmtArg::Str(s)) => Field::Str((*s).to_string()),
        None => {
            return Err(fail(
                "IndexError",
                format!("Replacement index {index} out of range for positional args tuple"),
            ));
        }
    };
    let mut field = field;
    let rest: Vec<char> = rest.chars().collect();
    let mut i = 0;
    while i < rest.len() {
        let start = i + 1;
        if rest[i] == '.' {
            i = start;
            while i < rest.len() && rest[i] != '.' && rest[i] != '[' {
                i += 1;
            }
            let attr: String = rest[start..i].iter().collect();
            if attr.is_empty() {
                return Err(value_error("Empty attribute in format string"));
            }
            field = attribute(&field, &attr)?;
        } else {
            i = start;
            while i < rest.len() && rest[i] != ']' {
                i += 1;
            }
            if i >= rest.len() {
                return Err(value_error("Missing ']' in format string"));
            }
            let key: String = rest[start..i].iter().collect();
            if key.is_empty() {
                return Err(value_error("Empty attribute in format string"));
            }
            i += 1;
            if i < rest.len() && rest[i] != '.' && rest[i] != '[' {
                return Err(value_error(
                    "Only '.' or '[' may follow ']' in format field specifier",
                ));
            }
            field = item(&field, &key)?;
        }
    }
    Ok(field)
}

/// `getattr(field, attr)` for the attributes numbers have.
fn attribute(field: &Field, attr: &str) -> Result<Field, Error> {
    let found = match (field, attr) {
        (Field::Num(n), "real") => Some(n.clone()),
        (Field::Num(n), "imag") => Some(match n.0 {
            Repr::Float(_) => Number::from(0.0),
            _ => Number::from(0),
        }),
        (Field::Num(n), "numerator") => match &n.0 {
            Repr::Int(_) => Some(n.clone()),
            Repr::Fraction { num, .. } => Some(Number::from(num.clone())),
            _ => None,
        },
        (Field::Num(n), "denominator") => match &n.0 {
            Repr::Int(_) => Some(Number::from(1)),
            Repr::Fraction { den, .. } => Some(Number::from(den.clone())),
            _ => None,
        },
        _ => None,
    };
    found.map(Field::Num).ok_or_else(|| {
        fail(
            "AttributeError",
            format!(
                "'{}' object has no attribute {}",
                field_type(field),
                str_repr(attr)
            ),
        )
    })
}

/// `field[key]`, with the key an `int` when it is all digits.
fn item(field: &Field, key: &str) -> Result<Field, Error> {
    let index = key
        .chars()
        .all(|c| c.is_ascii_digit())
        .then(|| key.parse::<usize>().ok());
    match (field, index) {
        (Field::Str(s), Some(Some(i))) => s
            .chars()
            .nth(i)
            .map(|c| Field::Str(c.to_string()))
            .ok_or_else(|| fail("IndexError", "string index out of range")),
        (Field::Str(_), _) => Err(type_error("string indices must be integers, not 'str'")),
        (f, _) => Err(type_error(format!(
            "'{}' object is not subscriptable",
            field_type(f)
        ))),
    }
}

fn build_string(
    format: &str,
    args: &[FmtArg<'_>],
    depth: i32,
    auto: &mut AutoNumber,
) -> Result<String, Error> {
    if depth <= 0 {
        return Err(value_error("Max string recursion exceeded"));
    }
    let c: Vec<char> = format.chars().collect();
    let mut pos = 0;
    let mut out = String::new();
    while pos < c.len() {
        let start = pos;
        let mut ch = '\0';
        let mut markup = false;
        while pos < c.len() {
            ch = c[pos];
            pos += 1;
            if ch == '{' || ch == '}' {
                markup = true;
                break;
            }
        }
        let at_end = pos >= c.len();
        let mut len = pos - start;
        if ch == '}' && markup && (at_end || c[pos] != '}') {
            return Err(value_error("Single '}' encountered in format string"));
        }
        if at_end && ch == '{' && markup {
            return Err(value_error("Single '{' encountered in format string"));
        }
        if markup {
            if c[pos] == ch {
                pos += 1;
                markup = false;
            } else {
                len -= 1;
            }
        }
        out.extend(&c[start..start + len]);
        if !markup {
            continue;
        }
        let field = parse_field(&c, &mut pos)?;
        let object = get_field(&field.name, args, auto)?;
        let object = match field.conversion {
            None => object,
            Some(conv) => {
                let repr = || match &object {
                    Field::Num(n) => number_repr(n),
                    Field::Str(s) => str_repr(s),
                };
                Field::Str(match conv {
                    's' => match &object {
                        Field::Num(n) => n.to_string(),
                        Field::Str(s) => s.clone(),
                    },
                    'r' => repr(),
                    'a' => ascii(&repr()),
                    c if c > ' ' && (c as u32) < 127 => {
                        return Err(value_error(format!("Unknown conversion specifier {c}")));
                    }
                    c => {
                        return Err(value_error(format!(
                            "Unknown conversion specifier \\x{:x}",
                            c as u32
                        )));
                    }
                })
            }
        };
        let spec = if field.expand {
            build_string(&field.spec, args, depth - 1, auto)?
        } else {
            field.spec
        };
        out += &match &object {
            Field::Num(n) => format_value(n, &spec)?,
            Field::Str(s) => format_string(s, &spec)?,
        };
    }
    Ok(out)
}
