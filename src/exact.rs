//! Python's `format()` for `Decimal` and `Fraction`: exact digits, rounded half to even.

use crate::Error;
use crate::number::BigInt;
use crate::pyfmt::{MAX_WIDTH, group_digits, value_error};
use crate::text::{decimal_digit, str_repr};

const MAX_INT_DIGITS: i64 = 4300;

struct Reader<'a>(&'a [char]);

impl<'a> Reader<'a> {
    fn take(&mut self, allowed: &str) -> Option<char> {
        let (&first, rest) = self.0.split_first()?;
        if !allowed.contains(first) {
            return None;
        }
        self.0 = rest;
        Some(first)
    }

    fn digits(&mut self) -> &'a [char] {
        let end = self.0.iter().take_while(|c| decimal_digit(**c).is_some());
        let (digits, rest) = self.0.split_at(end.count());
        self.0 = rest;
        digits
    }
}

struct Parts<'a> {
    fill: Option<char>,
    align: Option<char>,
    sign: Option<char>,
    no_neg_0: bool,
    alt: bool,
    width: &'a [char],
    grouping: Option<char>,
    precision: Option<&'a [char]>,
    ty: Option<char>,
}

fn split(spec: &[char]) -> Option<Parts<'_>> {
    let is_align = |c: char| "<>=^".contains(c);
    let (fill, align, rest) = match spec {
        [fill, align, rest @ ..] if is_align(*align) => (Some(*fill), Some(*align), rest),
        [align, rest @ ..] if is_align(*align) => (None, Some(*align), rest),
        _ => (None, None, spec),
    };
    let mut r = Reader(rest);
    let sign = r.take("+- ");
    let no_neg_0 = r.take("z").is_some();
    let alt = r.take("#").is_some();
    let width = r.digits();
    let grouping = r.take(",_");
    let precision = r.take(".").map(|_| r.digits());
    let ty = r.take("eEfFgGnN%");
    if !r.0.is_empty() || precision.is_some_and(<[char]>::is_empty) {
        return None;
    }
    Some(Parts {
        fill,
        align,
        sign,
        no_neg_0,
        alt,
        width,
        grouping,
        precision,
        ty,
    })
}

fn number(digits: &[char]) -> usize {
    digits.iter().fold(0usize, |n, &c| {
        let digit = decimal_digit(c).unwrap_or(0) as usize;
        n.saturating_mul(10).saturating_add(digit)
    })
}

fn leading_zero(digits: &[char]) -> bool {
    digits.len() > 1 && digits[0] == '0'
}

struct Layout {
    fill: char,
    align: char,
    positive: &'static str,
    zero_pad: bool,
    width: usize,
    grouping: Option<char>,
}

impl Layout {
    fn new(p: &Parts<'_>, zero_pad: bool, width: usize) -> Layout {
        Layout {
            fill: p.fill.unwrap_or(' '),
            align: p.align.unwrap_or('>'),
            positive: match p.sign {
                Some('+') => "+",
                Some(' ') => " ",
                _ => "",
            },
            zero_pad,
            width,
            grouping: p.grouping,
        }
    }

    fn sign(&self, negative: bool) -> &'static str {
        if negative { "-" } else { self.positive }
    }

    fn room(&self, sign: &str, tail: &str) -> i64 {
        self.width as i64 - sign.len() as i64 - tail.len() as i64
    }

    fn align(&self, sign: &str, body: &str) -> String {
        let padding = self.width.saturating_sub(sign.len() + body.chars().count());
        let fill = |n: usize| self.fill.to_string().repeat(n);
        match self.align {
            '<' => format!("{sign}{body}{}", fill(padding)),
            '=' => format!("{sign}{}{body}", fill(padding)),
            '^' => format!(
                "{}{sign}{body}{}",
                fill(padding / 2),
                fill(padding - padding / 2)
            ),
            _ => format!("{}{sign}{body}", fill(padding)),
        }
    }
}

fn increment(digits: &str) -> String {
    let kept = digits.trim_end_matches('9');
    let zeros = "0".repeat(digits.len() - kept.len());
    match kept.char_indices().next_back() {
        None => format!("1{zeros}"),
        Some((at, last)) => {
            let next = last.to_digit(10).and_then(|d| char::from_digit(d + 1, 10));
            format!("{}{}{zeros}", &kept[..at], next.unwrap_or(last))
        }
    }
}

fn rescale(digits: &str, exp: i64, target: i64) -> String {
    if digits == "0" || exp >= target {
        let zeros = if digits == "0" { 0 } else { exp - target };
        return format!("{digits}{}", "0".repeat(zeros as usize));
    }
    let keep = digits.len() as i64 + exp - target;
    if keep < 0 {
        return "0".into();
    }
    let (head, tail) = digits.split_at(keep as usize);
    let odd = head.ends_with(['1', '3', '5', '7', '9']);
    match tail.trim_end_matches('0') {
        rest if rest > "5" || (rest == "5" && odd) => increment(head),
        _ if head.is_empty() => "0".into(),
        _ => head.into(),
    }
}

pub(crate) fn round_places(digits: &str, exp: i64, places: usize) -> (String, i64) {
    let target = exp + digits.len() as i64 - places as i64;
    let mut rounded = rescale(digits, exp, target);
    if rounded.len() > places {
        rounded.pop();
        return (rounded, target + 1);
    }
    (rounded, target)
}

fn decimal_parts(spec: &[char], native: bool) -> Option<(Parts<'_>, Layout)> {
    let mut p = split(spec)?;
    let zero_pad = p.width.first() == Some(&'0');
    if zero_pad {
        p.width = &p.width[1..];
    }
    let precision = p.precision.unwrap_or_default();
    let known = if native {
        !p.alt && p.width.iter().chain(precision).all(char::is_ascii_digit)
    } else {
        !leading_zero(precision) && p.ty != Some('N')
    };
    let conflict = (zero_pad && p.align.is_some())
        || p.width.first() == Some(&'0')
        || p.grouping == Some('_')
        || (p.grouping.is_some() && matches!(p.ty, Some('n' | 'N')));
    if !known || conflict {
        return None;
    }
    let layout = Layout::new(&p, zero_pad, number(p.width));
    Some((p, layout))
}

pub(crate) fn format_decimal(
    neg: bool,
    coeff: &BigInt,
    exp: i32,
    spec: &str,
) -> Result<String, Error> {
    let spec: Vec<char> = spec.chars().collect();
    let nul = spec.iter().skip(1).position(|&c| c == '\0');
    let (p, layout) = decimal_parts(&spec[..nul.map_or(spec.len(), |at| at + 1)], true)
        .or_else(|| decimal_parts(&spec, false))
        .ok_or_else(|| value_error("invalid format string"))?;
    let too_long = || value_error("format specification exceeds internal limits of _decimal");
    let precision = p.precision.map(number);
    let general = matches!(p.ty, None | Some('g' | 'G' | 'n' | 'N'));
    let scientific = matches!(p.ty, Some('e' | 'E'));
    let zero = coeff.is_zero();
    let huge = !general && !scientific && !zero && exp > MAX_WIDTH as i32;
    if huge || layout.width > MAX_WIDTH || (!general && precision > Some(MAX_WIDTH)) {
        return Err(too_long());
    }
    let mut digits = coeff.to_string();
    let mut exp = i64::from(exp) + if p.ty == Some('%') { 2 } else { 0 };
    match precision {
        Some(n) if scientific && !zero => (digits, exp) = round_places(&digits, exp, n + 1),
        Some(n) if general && digits.len() > n.max(1) => {
            (digits, exp) = round_places(&digits, exp, n.max(1));
        }
        Some(n) if !general && !scientific => {
            digits = rescale(&digits, exp, -(n as i64));
            exp = -(n as i64);
        }
        _ => {}
    }
    if zero && exp > 0 && !general && !scientific {
        exp = 0;
    }
    let left = exp + digits.len() as i64;
    let point = match precision {
        Some(n) if scientific && zero => 1 - n as i64,
        _ if scientific || (general && (exp > 0 || left <= -6)) => 1,
        _ => left,
    };
    if point < -(MAX_WIDTH as i64) {
        return Err(too_long());
    }
    let (int, frac) = if point <= 0 {
        let zeros = "0".repeat(point.unsigned_abs() as usize);
        ("0".into(), format!("{zeros}{digits}"))
    } else if point as usize > digits.len() {
        let zeros = "0".repeat(point as usize - digits.len());
        (format!("{digits}{zeros}"), String::new())
    } else {
        let (int, frac) = digits.split_at(point as usize);
        (int.to_string(), frac.to_string())
    };
    let mut tail = if frac.is_empty() && !p.alt {
        String::new()
    } else {
        format!(".{frac}")
    };
    if left != point || scientific {
        let lower = matches!(p.ty, Some('e' | 'g' | 'n'));
        tail += &format!("{}{:+}", if lower { 'e' } else { 'E' }, left - point);
    }
    if p.ty == Some('%') {
        tail.push('%');
    }
    let sign = layout.sign(neg && !(p.no_neg_0 && digits.bytes().all(|b| b == b'0')));
    let room = if layout.zero_pad {
        layout.room(sign, &tail)
    } else {
        0
    };
    let int = group_digits(&int, room, layout.grouping, 3);
    Ok(layout.align(sign, &format!("{int}{tail}")))
}

fn check_int_digits(count: i64) -> Result<(), Error> {
    if count <= MAX_INT_DIGITS {
        return Ok(());
    }
    Err(value_error(
        "Exceeds the limit (4300 digits) for integer string conversion; \
         use sys.set_int_max_str_digits() to increase the limit",
    ))
}

fn int_digits(i: &BigInt) -> Result<String, Error> {
    let digits = i.abs().to_string();
    check_int_digits(digits.len() as i64)?;
    Ok(digits)
}

fn scaled(num: &BigInt, den: &BigInt, shift: i64) -> String {
    let power = BigInt::pow10(shift.unsigned_abs() as u32);
    let (num, den) = if shift >= 0 {
        (num.mul(&power), den.clone())
    } else {
        (num.clone(), den.mul(&power))
    };
    let (mut q, r) = num.divmod_floor(&den);
    let twice = r.add(&r);
    if twice > den || (twice == den && q.rem_floor(2) == 1) {
        q = q.add(&BigInt::one());
    }
    q.to_string()
}

fn python_scaled(num: &BigInt, den: &BigInt, shift: i64) -> Result<String, Error> {
    let size = |i: &BigInt| i.to_string().len() as i64;
    if num.is_zero() {
        return Ok("0".into());
    }
    check_int_digits(size(num) - size(den) + shift)?;
    let digits = scaled(num, den, shift);
    check_int_digits(digits.len() as i64)?;
    Ok(digits)
}

pub(crate) fn fraction_places(num: &BigInt, den: &BigInt, places: usize) -> String {
    let (whole, mut rest) = num.abs().divmod_floor(den);
    let mut digits = whole.to_string();
    let mut known = 0;
    while known <= places && !rest.is_zero() {
        let (nine, left) = rest.mul(&BigInt::pow10(9)).divmod_floor(den);
        digits += &format!("{:0>9}", nine.to_string());
        known += 9;
        rest = left;
    }
    if !rest.is_zero() {
        digits.push('1');
        known += 1;
    }
    let digits = rescale(&digits, -(known as i64), -(places as i64));
    let zeros = "0".repeat((places + 1).saturating_sub(digits.len()));
    let digits = format!("{zeros}{digits}");
    let (int, frac) = digits.split_at(digits.len() - places);
    let sign = if num.is_negative() { "-" } else { "" };
    let point = if places == 0 { "" } else { "." };
    format!("{sign}{}{point}{frac}", group_digits(int, 0, Some(','), 3))
}

fn significant(num: &BigInt, den: &BigInt, figures: usize) -> Result<(String, i64), Error> {
    if num.is_zero() {
        return Ok(("0".into(), 1 - figures as i64));
    }
    let (n, d) = (int_digits(num)?, int_digits(den)?);
    let size = n.len() as i64 - d.len() as i64 + i64::from(d <= n);
    let mut exponent = size - figures as i64;
    let mut digits = python_scaled(num, den, -exponent)?;
    if digits.len() == figures + 1 {
        digits.pop();
        exponent += 1;
    }
    Ok((digits, exponent))
}

pub(crate) fn format_fraction(num: &BigInt, den: &BigInt, spec: &str) -> Result<String, Error> {
    let invalid = || {
        value_error(format!(
            "Invalid format specifier {} for object of type 'Fraction'",
            str_repr(spec)
        ))
    };
    let chars: Vec<char> = spec.chars().collect();
    let mut p = split(&chars).ok_or_else(invalid)?;
    let zero_pad = leading_zero(p.width) && p.ty.is_some();
    if zero_pad {
        p.width = &p.width[1..];
    }
    let precision = p.precision.unwrap_or(&['6']);
    let known = match p.ty {
        None => !p.no_neg_0 && p.precision.is_none(),
        Some(ty) => !matches!(ty, 'n' | 'N'),
    };
    if !known
        || (zero_pad && p.align.is_some())
        || leading_zero(p.width)
        || leading_zero(precision)
        || !p.width.iter().chain(precision).all(char::is_ascii_digit)
    {
        return Err(invalid());
    }
    let layout = Layout::new(&p, zero_pad, number(p.width));
    let precision = number(precision);
    if layout.width > MAX_WIDTH || precision > MAX_WIDTH {
        return Err(value_error("Too many decimal digits in format string"));
    }
    let magnitude = num.abs();
    let group = |digits: &str| group_digits(digits, 0, p.grouping, 3);
    let Some(ty) = p.ty else {
        let mut body = group(&int_digits(num)?);
        if *den != BigInt::one() || p.alt {
            body = format!("{body}/{}", group(&int_digits(den)?));
        }
        return Ok(layout.align(layout.sign(num.is_negative()), &body));
    };
    let general = matches!(ty, 'g' | 'G');
    let mut suffix = String::new();
    let (digits, decimals) = if general || matches!(ty, 'e' | 'E') {
        let figures = if general {
            precision.max(1)
        } else {
            precision + 1
        };
        let (digits, exponent) = significant(&magnitude, den, figures)?;
        if !general || exponent > 0 || exponent + figures as i64 <= -4 {
            let e = exponent + figures as i64 - 1;
            let mark = if ty == 'e' || ty == 'g' { 'e' } else { 'E' };
            suffix = format!("{mark}{e:+03}");
            (digits, figures - 1)
        } else {
            (digits, exponent.unsigned_abs() as usize)
        }
    } else if ty == '%' {
        suffix.push('%');
        let digits = python_scaled(&magnitude, den, precision as i64 + 2)?;
        (digits, precision)
    } else {
        let digits = python_scaled(&magnitude, den, precision as i64)?;
        (digits, precision)
    };
    let sign = layout.sign(num.is_negative() && !(p.no_neg_0 && digits == "0"));
    let zeros = "0".repeat((decimals + 1).saturating_sub(digits.len()));
    let digits = format!("{zeros}{digits}");
    let (int, mut frac) = digits.split_at(digits.len() - decimals);
    if general && !p.alt {
        frac = frac.trim_end_matches('0');
    }
    let point = if frac.is_empty() && !p.alt { "" } else { "." };
    let tail = format!("{point}{frac}{suffix}");
    let mut room = 0;
    if layout.zero_pad {
        room = layout.room(sign, &tail);
        if p.grouping.is_some() {
            room = (3 * room).div_euclid(4) + 1;
        }
    }
    let int = group(&group_digits(int, room, None, 3));
    Ok(layout.align(sign, &format!("{int}{tail}")))
}
