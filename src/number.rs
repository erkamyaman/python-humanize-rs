//! Port of humanize's `src/humanize/number.py`: ordinals, digit grouping, numbers in words,
//! fractions, scientific notation, clamping and metric prefixes.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;
use std::sync::OnceLock;

use crate::pyfmt::{self, Arg, FmtArg, MAX_WIDTH};
use crate::{Error, Locale, exact};

/// A signed integer of any size, as base 2^32 limbs (least significant first, no high zeros).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct BigInt {
    neg: bool,
    mag: Vec<u32>,
}

fn trim(v: &mut Vec<u32>) {
    while v.last() == Some(&0) {
        v.pop();
    }
}

fn cmp_mag(a: &[u32], b: &[u32]) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn add_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut out = Vec::with_capacity(long.len() + 1);
    let mut carry = 0u64;
    for (i, &x) in long.iter().enumerate() {
        let s = u64::from(x) + u64::from(short.get(i).copied().unwrap_or(0)) + carry;
        out.push(s as u32);
        carry = s >> 32;
    }
    if carry > 0 {
        out.push(carry as u32);
    }
    out
}

fn sub_in_place(a: &mut Vec<u32>, b: &[u32]) {
    let mut borrow = 0i64;
    for (i, x) in a.iter_mut().enumerate() {
        let mut d = i64::from(*x) - i64::from(b.get(i).copied().unwrap_or(0)) - borrow;
        borrow = 0;
        if d < 0 {
            d += 1 << 32;
            borrow = 1;
        }
        *x = d as u32;
    }
    trim(a);
}

fn sub_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = a.to_vec();
    sub_in_place(&mut out, b);
    out
}

fn mul_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u32; a.len() + b.len()];
    for (i, &x) in a.iter().enumerate() {
        let mut carry = 0u64;
        for (j, &y) in b.iter().enumerate() {
            let t = u64::from(x) * u64::from(y) + u64::from(out[i + j]) + carry;
            out[i + j] = t as u32;
            carry = t >> 32;
        }
        out[i + b.len()] = carry as u32;
    }
    trim(&mut out);
    out
}

fn mul_small(a: &mut Vec<u32>, m: u32, add: u32) {
    let mut carry = u64::from(add);
    for x in a.iter_mut() {
        let t = u64::from(*x) * u64::from(m) + carry;
        *x = t as u32;
        carry = t >> 32;
    }
    if carry > 0 {
        a.push(carry as u32);
    }
}

fn divrem_small(a: &mut Vec<u32>, d: u32) -> u32 {
    let mut rem = 0u64;
    for x in a.iter_mut().rev() {
        let cur = (rem << 32) | u64::from(*x);
        *x = (cur / u64::from(d)) as u32;
        rem = cur % u64::from(d);
    }
    trim(a);
    rem as u32
}

fn bit_len(a: &[u32]) -> u64 {
    match a.last() {
        None => 0,
        Some(&top) => (a.len() as u64 - 1) * 32 + u64::from(32 - top.leading_zeros()),
    }
}

fn shl_mag(a: &[u32], n: u64) -> Vec<u32> {
    if a.is_empty() {
        return Vec::new();
    }
    let (words, bits) = ((n / 32) as usize, (n % 32) as u32);
    let mut out = vec![0u32; words];
    if bits == 0 {
        out.extend_from_slice(a);
    } else {
        let mut carry = 0u32;
        for &x in a {
            out.push((x << bits) | carry);
            carry = x >> (32 - bits);
        }
        if carry > 0 {
            out.push(carry);
        }
    }
    out
}

fn divrem_mag(a: &[u32], b: &[u32]) -> (Vec<u32>, Vec<u32>) {
    if cmp_mag(a, b) == Ordering::Less {
        return (Vec::new(), a.to_vec());
    }
    if b.len() == 1 {
        let mut q = a.to_vec();
        let r = divrem_small(&mut q, b[0]);
        return (q, if r == 0 { Vec::new() } else { vec![r] });
    }
    let mut q = vec![0u32; a.len()];
    let mut r: Vec<u32> = Vec::with_capacity(b.len() + 1);
    for i in (0..bit_len(a)).rev() {
        let mut carry = (a[(i / 32) as usize] >> (i % 32)) & 1;
        for x in r.iter_mut() {
            let next = *x >> 31;
            *x = (*x << 1) | carry;
            carry = next;
        }
        if carry > 0 {
            r.push(carry);
        }
        if cmp_mag(&r, b) != Ordering::Less {
            sub_in_place(&mut r, b);
            q[(i / 32) as usize] |= 1 << (i % 32);
        }
    }
    trim(&mut q);
    (q, r)
}

/// `x * 2**e`, exact while the result is a normal float.
fn ldexp(mut x: f64, mut e: i64) -> f64 {
    let pow2 = |k: i64| f64::from_bits(((k + 1023) as u64) << 52);
    while e > 1000 {
        x *= pow2(1000);
        e -= 1000;
    }
    while e < -1000 {
        x *= pow2(-1000);
        e += 1000;
    }
    x * pow2(e)
}

/// The sign, integer mantissa and binary exponent of a finite float: `x = ±m * 2**e`.
pub(crate) fn f64_parts(x: f64) -> (bool, u64, i64) {
    let bits = x.to_bits();
    let neg = bits >> 63 == 1;
    let exp = ((bits >> 52) & 0x7ff) as i64;
    let frac = bits & ((1 << 52) - 1);
    if exp == 0 {
        (neg, frac, -1074)
    } else {
        (neg, frac | (1 << 52), exp - 1075)
    }
}

impl BigInt {
    fn new(neg: bool, mut mag: Vec<u32>) -> BigInt {
        trim(&mut mag);
        let neg = neg && !mag.is_empty();
        BigInt { neg, mag }
    }

    pub(crate) fn from_u128(mut v: u128) -> BigInt {
        let mut mag = Vec::new();
        while v > 0 {
            mag.push(v as u32);
            v >>= 32;
        }
        BigInt { neg: false, mag }
    }

    pub(crate) fn from_i128(v: i128) -> BigInt {
        let mut b = BigInt::from_u128(v.unsigned_abs());
        b.neg = v < 0;
        b
    }

    pub(crate) fn one() -> BigInt {
        BigInt::from_u128(1)
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.mag.is_empty()
    }

    pub(crate) fn is_negative(&self) -> bool {
        self.neg
    }

    pub(crate) fn to_i128(&self) -> Option<i128> {
        if self.mag.len() > 4 {
            return None;
        }
        let u = self
            .mag
            .iter()
            .enumerate()
            .fold(0u128, |acc, (i, &x)| acc | (u128::from(x) << (32 * i)));
        if self.neg {
            0i128.checked_sub_unsigned(u)
        } else {
            i128::try_from(u).ok()
        }
    }

    pub(crate) fn abs(&self) -> BigInt {
        BigInt {
            neg: false,
            mag: self.mag.clone(),
        }
    }

    pub(crate) fn negate(&self) -> BigInt {
        BigInt::new(!self.neg, self.mag.clone())
    }

    pub(crate) fn pow10(k: u32) -> BigInt {
        let mut mag = vec![1];
        for _ in 0..k / 9 {
            mul_small(&mut mag, 1_000_000_000, 0);
        }
        for _ in 0..k % 9 {
            mul_small(&mut mag, 10, 0);
        }
        BigInt { neg: false, mag }
    }

    pub(crate) fn shl(&self, n: u64) -> BigInt {
        BigInt::new(self.neg, shl_mag(&self.mag, n))
    }

    /// Reads `[+-]?[0-9]+`.
    pub(crate) fn parse(s: &str) -> Option<BigInt> {
        let (neg, digits) = match s.as_bytes().first()? {
            b'-' => (true, &s[1..]),
            b'+' => (false, &s[1..]),
            _ => (false, s),
        };
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let mut mag = Vec::new();
        let head = digits.len() % 9;
        let mut chunks = vec![&digits[..head]];
        chunks.extend(
            digits.as_bytes()[head..]
                .chunks(9)
                .map(|c| std::str::from_utf8(c).unwrap_or_default()),
        );
        for chunk in chunks.into_iter().filter(|c| !c.is_empty()) {
            let scale = 10u32.pow(chunk.len() as u32);
            mul_small(&mut mag, scale, chunk.parse().unwrap_or(0));
        }
        Some(BigInt::new(neg, mag))
    }

    /// The digits of the magnitude in base `2**bits` (1, 3 or 4), lower case.
    pub(crate) fn to_radix_pow2(&self, bits: u32) -> String {
        if self.is_zero() {
            return "0".into();
        }
        let total = bit_len(&self.mag);
        let count = total.div_ceil(u64::from(bits));
        let bit = |i: u64| (self.mag[(i / 32) as usize] >> (i % 32)) & 1;
        (0..count)
            .rev()
            .map(|d| {
                let mut v = 0;
                for k in (0..u64::from(bits)).rev() {
                    let i = d * u64::from(bits) + k;
                    v = (v << 1) | if i < total { bit(i) } else { 0 };
                }
                char::from_digit(v, 16).unwrap_or('0')
            })
            .collect()
    }

    pub(crate) fn add(&self, o: &BigInt) -> BigInt {
        if self.neg == o.neg {
            return BigInt::new(self.neg, add_mag(&self.mag, &o.mag));
        }
        match cmp_mag(&self.mag, &o.mag) {
            Ordering::Less => BigInt::new(o.neg, sub_mag(&o.mag, &self.mag)),
            _ => BigInt::new(self.neg, sub_mag(&self.mag, &o.mag)),
        }
    }

    pub(crate) fn sub(&self, o: &BigInt) -> BigInt {
        self.add(&o.negate())
    }

    pub(crate) fn mul(&self, o: &BigInt) -> BigInt {
        BigInt::new(self.neg != o.neg, mul_mag(&self.mag, &o.mag))
    }

    /// Python's `divmod`: the quotient rounds toward negative infinity.
    pub(crate) fn divmod_floor(&self, o: &BigInt) -> (BigInt, BigInt) {
        let (q, r) = divrem_mag(&self.mag, &o.mag);
        let q = BigInt::new(self.neg != o.neg, q);
        let r = BigInt::new(self.neg, r);
        if !r.is_zero() && r.neg != o.neg {
            (q.sub(&BigInt::one()), r.add(o))
        } else {
            (q, r)
        }
    }

    /// The quotient rounded toward zero.
    pub(crate) fn div_trunc(&self, o: &BigInt) -> BigInt {
        BigInt::new(self.neg != o.neg, divrem_mag(&self.mag, &o.mag).0)
    }

    /// `self % m` with Python's sign rule, for `m > 0`.
    pub(crate) fn rem_floor(&self, m: u32) -> u32 {
        let r = divrem_small(&mut self.mag.clone(), m);
        if self.neg && r != 0 { m - r } else { r }
    }

    fn gcd(&self, o: &BigInt) -> BigInt {
        let (mut a, mut b) = (self.mag.clone(), o.mag.clone());
        while !b.is_empty() {
            let r = divrem_mag(&a, &b).1;
            a = b;
            b = r;
        }
        BigInt::new(false, a)
    }

    /// The float nearest to `self / o` (Python's `int / int`), infinite when too large.
    pub(crate) fn true_div(&self, o: &BigInt) -> f64 {
        let neg = self.neg != o.neg;
        if o.is_zero() {
            return f64::NAN;
        }
        if self.is_zero() {
            return if neg { -0.0 } else { 0.0 };
        }
        let shift = (55 - (bit_len(&self.mag) as i64 - bit_len(&o.mag) as i64)).min(1076);
        let (q, r) = if shift >= 0 {
            divrem_mag(&shl_mag(&self.mag, shift as u64), &o.mag)
        } else {
            divrem_mag(&self.mag, &shl_mag(&o.mag, (-shift) as u64))
        };
        let mut q64 = q
            .iter()
            .enumerate()
            .fold(0u64, |acc, (i, &x)| acc | (u64::from(x) << (32 * i)));
        if !r.is_empty() {
            q64 |= 1;
        }
        let x = ldexp(q64 as f64, -shift);
        if neg { -x } else { x }
    }

    /// The nearest float (Python's `float(int)`), infinite when too large.
    pub(crate) fn to_f64(&self) -> f64 {
        self.true_div(&BigInt::one())
    }

    /// `int(x)` for a finite float: truncates toward zero.
    pub(crate) fn from_f64(x: f64) -> BigInt {
        let (neg, m, e) = f64_parts(x.trunc());
        let m = BigInt::from_u128(u128::from(m));
        let mag = if e >= 0 {
            shl_mag(&m.mag, e as u64)
        } else {
            let mut v = m.mag;
            let s = (-e) as u64;
            if s >= 64 {
                Vec::new()
            } else {
                let u = v
                    .iter()
                    .enumerate()
                    .fold(0u64, |acc, (i, &x)| acc | (u64::from(x) << (32 * i)));
                v = BigInt::from_u128(u128::from(u >> s)).mag;
                v
            }
        };
        BigInt::new(neg, mag)
    }
}

impl fmt::Display for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut mag = self.mag.clone();
        let mut chunks = Vec::new();
        while !mag.is_empty() {
            chunks.push(divrem_small(&mut mag, 1_000_000_000));
        }
        let mut out = String::from(if self.neg { "-" } else { "" });
        match chunks.split_last() {
            None => out.push('0'),
            Some((top, rest)) => {
                out.push_str(&top.to_string());
                for c in rest.iter().rev() {
                    out.push_str(&format!("{c:09}"));
                }
            }
        }
        f.write_str(&out)
    }
}

impl PartialOrd for BigInt {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for BigInt {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.neg, other.neg) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => cmp_mag(&self.mag, &other.mag),
            (true, true) => cmp_mag(&other.mag, &self.mag),
        }
    }
}

/// A number as humanize takes it: a Python `int` of any size or a `float`, or, parsed from text,
/// an exact decimal (Python's `Decimal`) or fraction (Python's `Fraction`).
///
/// Every primitive integer and float converts with `From`; text parses with [`str::parse`]:
/// `"123"` is an integer, `"1234.50"` and `"1e3"` exact decimals, `"-7/2"` a fraction, and
/// `"inf"` and `"nan"` floats. `Display` gives Python's `str()`; comparisons are exact across
/// kinds, as in Python (`1 == 1.0`, and NaN equals nothing).
///
/// ```
/// use python_humanize_rs::Number;
/// let big: Number = "1000000000000000000000000000000".parse().unwrap();
/// assert_eq!(big.to_string(), "1000000000000000000000000000000");
/// assert_eq!(Number::from(0.1).to_string(), "0.1");
/// assert!(Number::from(1) == Number::from(1.0));
/// assert!("1/3".parse::<Number>().unwrap() < Number::from(0.34));
/// ```
#[derive(Debug, Clone)]
pub struct Number(pub(crate) Repr);

#[derive(Debug, Clone)]
pub(crate) enum Repr {
    Int(BigInt),
    Float(f64),
    /// `(-1)**neg * coeff * 10**exp`, keeping its digits as written (`1.10` stays `1.10`).
    Decimal {
        neg: bool,
        coeff: BigInt,
        exp: i32,
    },
    /// `num / den` in lowest terms, `den > 0`.
    Fraction {
        num: BigInt,
        den: BigInt,
    },
}

macro_rules! from_int {
    ($($t:ty),*) => {$(
        impl From<$t> for Number {
            fn from(v: $t) -> Self {
                Number(Repr::Int(BigInt::from_i128(v as i128)))
            }
        }
    )*};
}

from_int!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, usize);

impl From<u128> for Number {
    fn from(v: u128) -> Self {
        Number(Repr::Int(BigInt::from_u128(v)))
    }
}

impl From<f64> for Number {
    fn from(v: f64) -> Self {
        Number(Repr::Float(v))
    }
}

impl From<f32> for Number {
    fn from(v: f32) -> Self {
        Number(Repr::Float(v.into()))
    }
}

impl From<BigInt> for Number {
    fn from(v: BigInt) -> Self {
        Number(Repr::Int(v))
    }
}

/// The error of parsing a [`Number`] from text that is not one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseNumberError {
    input: String,
}

impl fmt::Display for ParseNumberError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid number: {:?}", self.input)
    }
}

impl std::error::Error for ParseNumberError {}

fn parse_decimal(s: &str) -> Option<Repr> {
    let (neg, body) = match s.as_bytes().first()? {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    let (mantissa, exp) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], body[i + 1..].parse::<i32>().ok()?),
        None => (body, 0),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if int.is_empty() && frac.is_empty() {
        return None;
    }
    if !(int.bytes().chain(frac.bytes())).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let coeff = BigInt::parse(&format!("{int}{frac}"))?;
    let exp = exp.checked_sub(i32::try_from(frac.len()).ok()?)?;
    Some(Repr::Decimal { neg, coeff, exp })
}

impl FromStr for Number {
    type Err = ParseNumberError;

    fn from_str(s: &str) -> Result<Number, ParseNumberError> {
        let err = || ParseNumberError { input: s.into() };
        if let Some(i) = BigInt::parse(s) {
            return Ok(Number(Repr::Int(i)));
        }
        if let Some((n, d)) = s.split_once('/') {
            let num = BigInt::parse(n).ok_or_else(err)?;
            let den = BigInt::parse(d).ok_or_else(err)?;
            if den.is_zero() || d.starts_with(['+', '-']) {
                return Err(err());
            }
            return Ok(Number::fraction(num, den));
        }
        let lower = s.trim_start_matches(['+', '-']).to_ascii_lowercase();
        if matches!(lower.as_str(), "inf" | "infinity" | "nan") {
            return s.parse::<f64>().map(Number::from).map_err(|_| err());
        }
        parse_decimal(s).map(Number).ok_or_else(err)
    }
}

/// An exact value for comparisons: a fraction with a positive denominator, or an infinity.
enum Exact {
    NegInf,
    Finite(BigInt, BigInt),
    PosInf,
}

impl Number {
    pub(crate) fn fraction(num: BigInt, den: BigInt) -> Number {
        let g = num.gcd(&den);
        let (mut num, mut den) = (num.div_trunc(&g), den.div_trunc(&g));
        if den.is_negative() {
            num = num.negate();
            den = den.negate();
        }
        Number(Repr::Fraction { num, den })
    }

    /// Python's `float(value)`: the nearest float, correctly rounded; infinite for an integer
    /// too large for a float (where Python raises `OverflowError`).
    ///
    /// ```
    /// use python_humanize_rs::Number;
    /// assert_eq!("1/3".parse::<Number>().unwrap().to_f64(), 1.0 / 3.0);
    /// assert_eq!(Number::from(u128::MAX).to_f64(), 3.402823669209385e38);
    /// ```
    pub fn to_f64(&self) -> f64 {
        match &self.0 {
            Repr::Int(i) => i.to_f64(),
            Repr::Float(x) => *x,
            Repr::Decimal { neg, coeff, exp } => {
                let sign = if *neg { "-" } else { "" };
                format!("{sign}{coeff}e{exp}").parse().unwrap_or(f64::NAN)
            }
            Repr::Fraction { num, den } => num.true_div(den),
        }
    }

    pub(crate) fn python_float(&self) -> Result<f64, Error> {
        let x = self.to_f64();
        match self.0 {
            Repr::Int(_) if x.is_infinite() => {
                Err(Error::Overflow("int too large to convert to float".into()))
            }
            Repr::Fraction { .. } if x.is_infinite() => Err(Error::Overflow(
                "integer division result too large for a float".into(),
            )),
            _ => Ok(x),
        }
    }

    fn check_float_range(&self) -> Result<(), Error> {
        match &self.0 {
            Repr::Int(i) if i.mag.len() < 32 => Ok(()),
            _ => self.python_float().map(drop),
        }
    }

    /// Python's `int(value)`: the integer part, rounded toward zero; `None` for NaN and the
    /// infinities (where Python raises).
    ///
    /// ```
    /// use python_humanize_rs::Number;
    /// assert_eq!(Number::from(-3.9).trunc(), Some(Number::from(-3)));
    /// assert_eq!("1234567.891".parse::<Number>().unwrap().trunc(), Some(Number::from(1234567)));
    /// assert_eq!(Number::from(f64::NAN).trunc(), None);
    /// ```
    pub fn trunc(&self) -> Option<Number> {
        self.trunc_int().map(Number::from)
    }

    pub(crate) fn trunc_int(&self) -> Option<BigInt> {
        match &self.0 {
            Repr::Int(i) => Some(i.clone()),
            Repr::Float(x) => x.is_finite().then(|| BigInt::from_f64(*x)),
            Repr::Decimal { neg, coeff, exp } => {
                let digits = coeff.to_string();
                let mag = if coeff.is_zero() {
                    BigInt::default()
                } else if *exp >= 0 {
                    coeff.mul(&BigInt::pow10(exp.unsigned_abs()))
                } else {
                    let whole = digits.len().saturating_sub(exp.unsigned_abs() as usize);
                    BigInt::parse(&digits[..whole]).unwrap_or_default()
                };
                Some(if *neg { mag.negate() } else { mag })
            }
            Repr::Fraction { num, den } => Some(num.div_trunc(den)),
        }
    }

    /// `false` for a float NaN or infinity and for a decimal too large for a float, which
    /// humanize shows as infinity too.
    pub(crate) fn is_finite(&self) -> bool {
        match &self.0 {
            Repr::Float(_) | Repr::Decimal { .. } => self.to_f64().is_finite(),
            _ => true,
        }
    }

    fn finite_int(&self) -> Result<BigInt, String> {
        self.is_finite()
            .then(|| self.trunc_int())
            .flatten()
            .ok_or_else(|| not_finite(self.to_f64()))
    }

    pub(crate) fn type_name(&self) -> &'static str {
        match self.0 {
            Repr::Int(_) => "int",
            Repr::Float(_) => "float",
            Repr::Decimal { .. } => "Decimal",
            Repr::Fraction { .. } => "Fraction",
        }
    }

    fn place(&self) -> Option<(i8, i64)> {
        let len = |i: &BigInt| i.abs().to_string().len() as i64;
        let (negative, zero, power) = match &self.0 {
            Repr::Int(i) => (i.is_negative(), i.is_zero(), len(i)),
            Repr::Float(x) if x.is_nan() => return None,
            Repr::Float(x) if x.is_infinite() => (*x < 0.0, false, i64::MAX / 2),
            Repr::Float(x) => (*x < 0.0, *x == 0.0, x.abs().log10().ceil() as i64),
            Repr::Decimal { neg, coeff, exp } => {
                (*neg, coeff.is_zero(), i64::from(*exp) + len(coeff))
            }
            Repr::Fraction { num, den } => {
                (num.is_negative(), num.is_zero(), len(num) - len(den) + 1)
            }
        };
        Some(match (zero, negative) {
            (true, _) => (0, 0),
            (_, true) => (-1, power),
            _ => (1, power),
        })
    }

    fn exact(&self, shift: i64) -> Option<Exact> {
        Some(match &self.0 {
            Repr::Int(i) => Exact::Finite(i.clone(), BigInt::one()),
            Repr::Float(x) if x.is_nan() => return None,
            Repr::Float(x) if x.is_infinite() => {
                if *x > 0.0 {
                    Exact::PosInf
                } else {
                    Exact::NegInf
                }
            }
            Repr::Float(x) => {
                let (neg, m, e) = f64_parts(*x);
                let m = BigInt::new(neg, BigInt::from_u128(u128::from(m)).mag);
                if e >= 0 {
                    Exact::Finite(m.shl(e as u64), BigInt::one())
                } else {
                    Exact::Finite(m, BigInt::one().shl((-e) as u64))
                }
            }
            Repr::Decimal { neg, coeff, exp } => {
                let c = if *neg { coeff.negate() } else { coeff.clone() };
                let exp = i64::from(*exp) + shift;
                let p = BigInt::pow10(exp.unsigned_abs() as u32);
                if exp >= 0 {
                    Exact::Finite(c.mul(&p), BigInt::one())
                } else {
                    Exact::Finite(c, p)
                }
            }
            Repr::Fraction { num, den } => Exact::Finite(num.clone(), den.clone()),
        })
    }
}

impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool {
        self.partial_cmp(other) == Some(Ordering::Equal)
    }
}

impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        let decimal = |n: &Number| match n.0 {
            Repr::Decimal { exp, .. } => Some(i64::from(exp)),
            _ => None,
        };
        let exps = (decimal(self), decimal(other));
        let mut shift = 0;
        if exps.0.or(exps.1).is_some() {
            let ((sign, a), (other_sign, b)) = (self.place()?, other.place()?);
            if sign != other_sign || sign == 0 {
                return Some(sign.cmp(&other_sign));
            }
            if (a - b).abs() > 3 {
                return Some(if sign > 0 { a.cmp(&b) } else { b.cmp(&a) });
            }
            if let (Some(a), Some(b)) = exps {
                shift = -a.min(b);
            }
        }
        let rank = |e: &Exact| match e {
            Exact::NegInf => 0,
            Exact::Finite(..) => 1,
            Exact::PosInf => 2,
        };
        let (a, b) = (self.exact(shift)?, other.exact(shift)?);
        Some(match (&a, &b) {
            (Exact::Finite(n1, d1), Exact::Finite(n2, d2)) => n1.mul(d2).cmp(&n2.mul(d1)),
            _ => rank(&a).cmp(&rank(&b)),
        })
    }
}

/// Python's `str(Decimal)`.
pub(crate) fn decimal_str(neg: bool, coeff: &BigInt, exp: i32) -> String {
    let digits = coeff.to_string();
    let len = digits.len() as i64;
    let leftdigits = i64::from(exp) + len;
    let dotplace = if exp <= 0 && leftdigits > -6 {
        leftdigits
    } else {
        1
    };
    let (int, frac) = if dotplace <= 0 {
        (
            "0".to_string(),
            format!(".{}{digits}", "0".repeat((-dotplace) as usize)),
        )
    } else if dotplace >= len {
        (
            format!("{digits}{}", "0".repeat((dotplace - len) as usize)),
            String::new(),
        )
    } else {
        let (a, b) = digits.split_at(dotplace as usize);
        (a.to_string(), format!(".{b}"))
    };
    let exp = if leftdigits == dotplace {
        String::new()
    } else {
        format!("E{:+}", leftdigits - dotplace)
    };
    format!("{}{int}{frac}{exp}", if neg { "-" } else { "" })
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Repr::Int(i) => write!(f, "{i}"),
            Repr::Float(x) => f.write_str(&pyfmt::float_repr(*x)),
            Repr::Decimal { neg, coeff, exp } => f.write_str(&decimal_str(*neg, coeff, *exp)),
            Repr::Fraction { num, den } if *den == BigInt::one() => write!(f, "{num}"),
            Repr::Fraction { num, den } => write!(f, "{num}/{den}"),
        }
    }
}

/// humanize's text for a float that is not finite.
fn not_finite(x: f64) -> String {
    if x.is_nan() {
        "NaN"
    } else if x < 0.0 {
        "-Inf"
    } else {
        "+Inf"
    }
    .into()
}

/// The grammatical gender of an ordinal suffix, for the languages that have one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Gender {
    /// Masculine (humanize's default, `"male"`).
    #[default]
    Male,
    /// Feminine (`"female"`).
    Female,
}

/// Options of [`ordinal`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OrdinalOptions {
    /// The gender of the suffix. Default: [`Gender::Male`].
    pub gender: Gender,
}

const ORDINAL_SUFFIXES: [&str; 10] = ["th", "st", "nd", "rd", "th", "th", "th", "th", "th", "th"];
const MALE_CONTEXTS: [&str; 10] = [
    "0 (male)", "1 (male)", "2 (male)", "3 (male)", "4 (male)", "5 (male)", "6 (male)", "7 (male)",
    "8 (male)", "9 (male)",
];
const FEMALE_CONTEXTS: [&str; 10] = [
    "0 (female)",
    "1 (female)",
    "2 (female)",
    "3 (female)",
    "4 (female)",
    "5 (female)",
    "6 (female)",
    "7 (female)",
    "8 (female)",
    "9 (female)",
];
const APNUMBER_WORDS: [&str; 10] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];
const POWERS: [u32; 12] = [3, 6, 9, 12, 15, 18, 21, 24, 27, 30, 33, 100];
const HUMAN_POWERS: [&str; 12] = [
    "thousand",
    "million",
    "billion",
    "trillion",
    "quadrillion",
    "quintillion",
    "sextillion",
    "septillion",
    "octillion",
    "nonillion",
    "decillion",
    "googol",
];

/// Options of [`intword`].
#[derive(Debug, Clone, PartialEq)]
pub struct IntWordOptions {
    /// The printf-style format of the number part. Default: `"%.1f"`.
    pub format: String,
}

impl Default for IntWordOptions {
    fn default() -> Self {
        IntWordOptions {
            format: "%.1f".into(),
        }
    }
}

/// Options of [`scientific`].
#[derive(Debug, Clone, PartialEq)]
pub struct ScientificOptions {
    /// Digits after the decimal point, at most 10,000,000. Default: `2`.
    pub precision: usize,
}

impl Default for ScientificOptions {
    fn default() -> Self {
        ScientificOptions { precision: 2 }
    }
}

/// Options of [`clamp`].
#[derive(Debug, Clone, PartialEq)]
pub struct ClampOptions {
    /// The `str.format` format of the number (`"{:.2%}"`, `"{0:.2f} units"`). Default: `"{:}"`.
    pub format: String,
    /// The smallest value shown; below it the floor is shown after `floor_token`. Default: none.
    pub floor: Option<Number>,
    /// The largest value shown; above it the ceiling is shown after `ceil_token`. Default: none.
    pub ceil: Option<Number>,
    /// The text before a clamped floor. Default: `"<"`.
    pub floor_token: String,
    /// The text before a clamped ceiling. Default: `">"`.
    pub ceil_token: String,
}

impl Default for ClampOptions {
    fn default() -> Self {
        ClampOptions {
            format: "{:}".into(),
            floor: None,
            ceil: None,
            floor_token: "<".into(),
            ceil_token: ">".into(),
        }
    }
}

/// Options of [`metric`].
#[derive(Debug, Clone, PartialEq)]
pub struct MetricOptions {
    /// The base unit after the prefix (`"V"`, `"Hz"`). Default: `""`.
    pub unit: String,
    /// The number of significant digits. Python's negative numbers act like `0`. Default: `3`.
    pub precision: usize,
}

impl Default for MetricOptions {
    fn default() -> Self {
        MetricOptions {
            unit: String::new(),
            precision: 3,
        }
    }
}

pub(crate) fn check_finite(x: f64) -> Result<(), Error> {
    if x.is_nan() {
        return Err(Error::NanToInteger);
    }
    if x.is_infinite() {
        return Err(Error::Overflow(
            "cannot convert float infinity to integer".into(),
        ));
    }
    Ok(())
}

/// An `n` for `ngettext` that picks the same plural form as `ceil(x)`: huge values keep their
/// last six digits.
fn plural_count(x: f64) -> Result<i64, Error> {
    check_finite(x)?;
    let c = x.ceil();
    if c.abs() < 1e15 {
        return Ok(c as i64);
    }
    let digits = format!("{:.0}", c.abs());
    let tail: i64 = digits[digits.len() - 6..].parse().unwrap_or(0);
    let n = 1_000_000_000 + tail;
    Ok(if c < 0.0 { -n } else { n })
}

impl Locale {
    /// `ordinal`: the number with its ordinal suffix (`1st`, `2nd`, `103rd`, `111th`), after
    /// truncating it to an integer like Python's `int()`. NaN and the infinities give `NaN`,
    /// `+Inf` and `-Inf`.
    ///
    /// ```
    /// use python_humanize_rs::{Gender, Locale, OrdinalOptions};
    /// let fr = Locale::new("fr_FR").unwrap();
    /// assert_eq!(fr.ordinal(1, &OrdinalOptions::default()), "1er");
    /// assert_eq!(fr.ordinal(1, &OrdinalOptions { gender: Gender::Female }), "1ère");
    /// ```
    pub fn ordinal(&self, value: impl Into<Number>, options: &OrdinalOptions) -> String {
        let int = match value.into().finite_int() {
            Ok(int) => int,
            Err(text) => return text,
        };
        let rem = int.rem_floor(100);
        let digit = if (11..=13).contains(&rem) {
            0
        } else {
            (rem % 10) as usize
        };
        let context = match options.gender {
            Gender::Male => MALE_CONTEXTS[digit],
            Gender::Female => FEMALE_CONTEXTS[digit],
        };
        format!("{int}{}", self.pgettext(context, ORDINAL_SUFFIXES[digit]))
    }

    /// `intcomma`: the number with its thousands grouped (`1,000,000`), in this locale's
    /// separators. `ndigits` rounds to that many decimals, at most 10,000,000 (an integer is then
    /// a float, as in Python); without it floats keep their shortest digits and exact decimals
    /// their own.
    ///
    /// ```
    /// use python_humanize_rs::Locale;
    /// let de = Locale::new("de_DE").unwrap();
    /// assert_eq!(de.intcomma(1_234_567.25, None), "1.234.567,25");
    /// assert_eq!(de.intcomma(1234.5454545, Some(2)), "1.234,55");
    /// ```
    pub fn intcomma(&self, value: impl Into<Number>, ndigits: Option<usize>) -> String {
        let value = value.into();
        if !value.is_finite() {
            return not_finite(value.to_f64());
        }
        let ndigits = ndigits.map(|n| n.min(MAX_WIDTH));
        let result = match (&value.0, ndigits) {
            (Repr::Fraction { num, den }, Some(n)) => Ok(exact::fraction_places(num, den, n)),
            (_, Some(n)) => pyfmt::format_value(&value, &format!(",.{n}f")),
            _ => pyfmt::format_value(&value, ","),
        }
        .unwrap_or_else(|_| {
            // Python raises OverflowError for an int too large for a float; keep its digits.
            let int = pyfmt::format_value(&value, ",").unwrap_or_else(|_| value.to_string());
            match ndigits {
                Some(n) if n > 0 => format!("{int}.{}", "0".repeat(n)),
                _ => int,
            }
        });
        let (ts, ds) = (self.thousands_separator(), self.decimal_separator());
        if ts == "," && ds == "." {
            return result;
        }
        result
            .chars()
            .map(|c| match c {
                ',' => ts.to_string(),
                '.' => ds.to_string(),
                c => c.to_string(),
            })
            .collect()
    }

    /// `intword`: a large number in words (`1.2 million`, `8.1 decillion`, `1.0 googol`), after
    /// truncating it to an integer. Numbers below a thousand stay digits.
    ///
    /// Fails when `format` is not a printf format Python can apply to one float, when its output
    /// does not read back as a finite float (`%.1f%%`), and when the number is an integer or
    /// fraction too large for a float (Python's `OverflowError`).
    ///
    /// ```
    /// use python_humanize_rs::{IntWordOptions, Locale};
    /// let fr = Locale::new("fr_FR").unwrap();
    /// assert_eq!(fr.intword(1_200_000_000, &IntWordOptions::default()).unwrap(), "1,2 milliards");
    /// ```
    pub fn intword(
        &self,
        value: impl Into<Number>,
        options: &IntWordOptions,
    ) -> Result<String, Error> {
        let value = value.into();
        value.check_float_range()?;
        let int = match value.finite_int() {
            Ok(int) => int,
            Err(text) => return Ok(text),
        };
        let prefix = if int.is_negative() { "-" } else { "" };
        let int = int.abs();
        static TABLE: OnceLock<Vec<BigInt>> = OnceLock::new();
        let powers = TABLE.get_or_init(|| POWERS.iter().map(|&p| BigInt::pow10(p)).collect());
        if int < powers[0] {
            return Ok(format!("{prefix}{int}"));
        }
        let mut ordinal = powers.iter().filter(|p| **p <= int).count();
        let largest = ordinal == powers.len();
        ordinal -= 1;
        let chopped = int.true_div(&powers[ordinal]);
        let format = &options.format;
        let mut rounded = pyfmt::parse_float(&pyfmt::percent(format, &[Arg::Float(chopped)])?)?;
        if !largest {
            let ratio = BigInt::pow10(POWERS[ordinal + 1] - POWERS[ordinal]);
            if Number::from(rounded) == Number::from(ratio) {
                ordinal += 1;
                rounded = 1.0;
            }
        }
        let word = HUMAN_POWERS[ordinal];
        let unit = self.ngettext(word, word, plural_count(rounded)?);
        let number =
            pyfmt::percent(format, &[Arg::Float(rounded)])?.replace('.', self.decimal_separator());
        Ok(format!("{prefix}{number} {unit}"))
    }

    /// `apnumber`: zero to nine in words, Associated Press style; other numbers as digits, after
    /// truncating to an integer.
    ///
    /// ```
    /// use python_humanize_rs::Locale;
    /// let de = Locale::new("de_DE").unwrap();
    /// assert_eq!(de.apnumber(7), "sieben");
    /// assert_eq!(de.apnumber(10), "10");
    /// ```
    pub fn apnumber(&self, value: impl Into<Number>) -> String {
        let int = match value.into().finite_int() {
            Ok(int) => int,
            Err(text) => return text,
        };
        match int.to_i128() {
            Some(n @ 0..=9) => self.gettext(APNUMBER_WORDS[n as usize]).to_string(),
            _ => int.to_string(),
        }
    }
}

/// `ordinal` in English: `1st`, `2nd`, `103rd`, `111th`. See [`Locale::ordinal`].
///
/// ```
/// use python_humanize_rs::{ordinal, OrdinalOptions};
/// assert_eq!(ordinal(103, &OrdinalOptions::default()), "103rd");
/// assert_eq!(ordinal(111, &OrdinalOptions::default()), "111th");
/// ```
pub fn ordinal(value: impl Into<Number>, options: &OrdinalOptions) -> String {
    Locale::english().ordinal(value, options)
}

/// `intcomma` in English: `1,000,000`. See [`Locale::intcomma`].
///
/// ```
/// use python_humanize_rs::intcomma;
/// assert_eq!(intcomma(1_000_000, None), "1,000,000");
/// assert_eq!(intcomma(14308.40, Some(1)), "14,308.4");
/// ```
pub fn intcomma(value: impl Into<Number>, ndigits: Option<usize>) -> String {
    Locale::english().intcomma(value, ndigits)
}

/// `intword` in English: `1.2 billion`. See [`Locale::intword`].
///
/// ```
/// use python_humanize_rs::{intword, IntWordOptions};
/// assert_eq!(intword(1_200_000_000, &IntWordOptions::default()).unwrap(), "1.2 billion");
/// let three = IntWordOptions { format: "%0.3f".into() };
/// assert_eq!(intword(1_234_000, &three).unwrap(), "1.234 million");
/// ```
pub fn intword(value: impl Into<Number>, options: &IntWordOptions) -> Result<String, Error> {
    Locale::english().intword(value, options)
}

/// `apnumber` in English: `five`, `10`. See [`Locale::apnumber`].
///
/// ```
/// use python_humanize_rs::apnumber;
/// assert_eq!(apnumber(5), "five");
/// assert_eq!(apnumber(10), "10");
/// ```
pub fn apnumber(value: impl Into<Number>) -> String {
    Locale::english().apnumber(value)
}

/// The fraction nearest to `x` (with `|x| < 1`) whose denominator is at most `max_den`, as
/// `Fraction(x).limit_denominator(max_den)` finds it.
fn limit_denominator(x: f64, max_den: i64) -> (i64, i64) {
    if x == 0.0 {
        return (0, 1);
    }
    let (neg, mut m, mut e) = f64_parts(x);
    while m & 1 == 0 && e < 0 {
        m >>= 1;
        e += 1;
    }
    let m = if neg { -(m as i64) } else { m as i64 };
    if e >= 0 {
        return (m << e, 1);
    }
    if -e <= 9 && (1i64 << -e) <= max_den {
        return (m, 1 << -e);
    }
    let den = BigInt::one().shl((-e) as u64);
    let (mut n, mut d) = (BigInt::from_i128(m.into()), den.clone());
    let (mut p0, mut q0, mut p1, mut q1) = (0i64, 1i64, 1i64, 0i64);
    loop {
        let (a, r) = n.divmod_floor(&d);
        let a = a.to_i128();
        let q2 = if q1 == 0 {
            Some(q0)
        } else {
            a.and_then(|a| a.checked_mul(q1.into()))
                .and_then(|aq| aq.checked_add(q0.into()))
                .filter(|&q2| q2 <= i128::from(max_den))
                .map(|q2| q2 as i64)
        };
        let (Some(q2), Some(a)) = (q2, a) else {
            break;
        };
        let a = a as i64;
        (p0, q0, p1, q1) = (p1, q1, p0 + a * p1, q2);
        n = d;
        d = r;
    }
    let k = (max_den - q0).div_euclid(q1);
    let bound = d.mul(&BigInt::from_i128((2 * (q0 + k * q1)).into()));
    if bound <= den {
        (p1, q1)
    } else {
        (p0 + k * p1, q0 + k * q1)
    }
}

/// `fractional`: the number as a fraction or mixed fraction with a denominator of at most
/// 1000 (`3/10`, `1 3/10`, `1/3`), or a whole number.
///
/// ```
/// use python_humanize_rs::fractional;
/// assert_eq!(fractional(0.3), "3/10");
/// assert_eq!(fractional(1.3), "1 3/10");
/// assert_eq!(fractional(1.0 / 3.0), "1/3");
/// assert_eq!(fractional(1), "1");
/// ```
pub fn fractional(value: impl Into<Number>) -> String {
    let number = value.into().to_f64();
    if !number.is_finite() {
        return not_finite(number);
    }
    let whole = number.trunc();
    let (numerator, denominator) = limit_denominator(number - whole, 1000);
    if denominator == 1 {
        return format!("{:.0}", whole + numerator as f64 + 0.0);
    }
    if whole == 0.0 {
        return format!("{numerator}/{denominator}");
    }
    format!("{whole:.0} {}/{denominator}", numerator.abs())
}

const SUPERSCRIPTS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];

/// `scientific`: the number as `z.wq x 10ⁿ`.
///
/// ```
/// use python_humanize_rs::{scientific, ScientificOptions};
/// assert_eq!(scientific(0.3, &ScientificOptions::default()), "3.00 x 10⁻¹");
/// assert_eq!(scientific(-1000, &ScientificOptions::default()), "-1.00 x 10³");
/// assert_eq!(scientific(1000, &ScientificOptions { precision: 1 }), "1.0 x 10³");
/// ```
pub fn scientific(value: impl Into<Number>, options: &ScientificOptions) -> String {
    let x = value.into().to_f64();
    if !x.is_finite() {
        return not_finite(x);
    }
    let n = pyfmt::float_body(x, 'e', options.precision.min(MAX_WIDTH), false, false);
    let n = if x.is_sign_negative() {
        format!("-{n}")
    } else {
        n
    };
    let (mantissa, exponent) = n.split_once('e').unwrap_or((&n, "0"));
    let exponent: i64 = exponent.parse().unwrap_or(0);
    let exponent: String = exponent
        .to_string()
        .chars()
        .map(|c| match c.to_digit(10) {
            Some(d) => SUPERSCRIPTS[d as usize],
            None => '⁻',
        })
        .collect();
    format!("{mantissa} x 10{exponent}")
}

/// `clamp`: the number formatted with `format` (Python's `str.format`), or, when it is below
/// `floor` or above `ceil`, that limit formatted after its token (`<0.01`, `>99%`).
///
/// Fails when `format` is not one Python can apply to one number, when the number is an integer
/// or fraction too large for a float (Python's `OverflowError`), and when an exact decimal is
/// compared with a limit that is NaN (`InvalidOperation`).
///
/// ```
/// use python_humanize_rs::{clamp, ClampOptions};
/// assert_eq!(clamp(123.456, &ClampOptions::default()).unwrap(), "123.456");
/// let floor = ClampOptions { floor: Some(0.01.into()), ..Default::default() };
/// assert_eq!(clamp(0.0001, &floor).unwrap(), "<0.01");
/// let percent = ClampOptions { format: "{:.0%}".into(), ceil: Some(0.99.into()), ..Default::default() };
/// assert_eq!(clamp(0.999, &percent).unwrap(), ">99%");
/// ```
pub fn clamp(value: impl Into<Number>, options: &ClampOptions) -> Result<String, Error> {
    let value = value.into();
    let x = value.python_float()?;
    if !x.is_finite() {
        return Ok(not_finite(x));
    }
    let is_beyond = |limit: &Number, side: Ordering| {
        let order = value.partial_cmp(limit);
        if order.is_none() && matches!(value.0, Repr::Decimal { .. }) {
            return Err(invalid_operation());
        }
        Ok(order == Some(side))
    };
    let (value, token) = match (&options.floor, &options.ceil) {
        (Some(floor), _) if is_beyond(floor, Ordering::Less)? => {
            (floor, options.floor_token.as_str())
        }
        (_, Some(ceil)) if is_beyond(ceil, Ordering::Greater)? => {
            (ceil, options.ceil_token.as_str())
        }
        _ => (&value, ""),
    };
    let text = pyfmt::str_format(&options.format, &[FmtArg::Num(value)])?;
    Ok(format!("{token}{text}"))
}

const DECIMAL_DIGITS: usize = 28;

fn invalid_operation() -> Error {
    Error::InvalidFormat {
        exception: "decimal.InvalidOperation",
        message: "[<class 'decimal.InvalidOperation'>]".into(),
    }
}

fn scale_down(value: &Number, power: u32) -> Number {
    let ten = || BigInt::pow10(power);
    Number(match &value.0 {
        Repr::Int(i) => Repr::Float(i.true_div(&ten())),
        Repr::Float(x) => Repr::Float(x / ten().to_f64()),
        Repr::Decimal { neg, coeff, exp } => {
            let exp = i64::from(*exp) - i64::from(power);
            let mut digits = coeff.to_string();
            let mut rounded = exp;
            if digits.len() > DECIMAL_DIGITS {
                (digits, rounded) = exact::round_places(&digits, exp, DECIMAL_DIGITS);
            }
            Repr::Decimal {
                neg: *neg,
                coeff: BigInt::parse(&digits).unwrap_or_default(),
                exp: rounded as i32,
            }
        }
        Repr::Fraction { num, den } => return Number::fraction(num.clone(), den.mul(&ten())),
    })
}

fn fixed(value: &Number, digits: usize) -> Result<String, Error> {
    let Repr::Float(x) = value.0 else {
        return pyfmt::format_value(value, &format!(".{digits}f"));
    };
    pyfmt::check_precision(digits)?;
    let body = pyfmt::float_body(x, 'f', digits, false, false);
    Ok(if x.is_sign_negative() {
        format!("-{body}")
    } else {
        body
    })
}

/// `metric`: the number with a metric SI prefix and `unit` (`1.50 kV`, `220 μF`), keeping
/// `precision` significant digits. Numbers too large or small for a prefix use
/// [`scientific`].
///
/// Exact decimals and fractions round exactly, half to even. Below 1 they count as floats;
/// Python does the same for a `Fraction` and raises `TypeError` for a `Decimal`.
///
/// Fails when a number too large or small for a prefix meets `precision: 0` (Python asks
/// `scientific` for `-1` digits), when an exact decimal needs more than 28 digits
/// (`InvalidOperation`), and when the number is an integer or fraction too large for a float
/// (`OverflowError`).
///
/// ```
/// use python_humanize_rs::{metric, MetricOptions, Number};
/// let volts = MetricOptions { unit: "V".into(), ..Default::default() };
/// assert_eq!(metric(1500, &volts).unwrap(), "1.50 kV");
/// assert_eq!(metric(220e-6, &MetricOptions { unit: "F".into(), ..Default::default() }).unwrap(), "220 μF");
/// assert_eq!(metric(1e40, &MetricOptions::default()).unwrap(), "1.00 x 10⁴⁰");
/// let exact: Number = "2.675".parse().unwrap();
/// assert_eq!(metric(exact, &volts).unwrap(), "2.68 V");
/// ```
pub fn metric(value: impl Into<Number>, options: &MetricOptions) -> Result<String, Error> {
    let value = value.into();
    let unit = options.unit.as_str();
    let x = value.python_float()?;
    if !x.is_finite() {
        return Ok(not_finite(x));
    }
    let mut exponent = if x != 0.0 {
        x.abs().log10().floor() as i32
    } else {
        0
    };
    if !(-30..33).contains(&exponent) {
        let Some(precision) = options.precision.checked_sub(1) else {
            return Err(pyfmt::value_error("Format specifier missing precision"));
        };
        pyfmt::check_precision(precision)?;
        let text = scientific(x, &ScientificOptions { precision });
        return Ok(format!("{text}{unit}"));
    }
    let digits_for = |e: i32| {
        options
            .precision
            .saturating_sub(e.rem_euclid(3) as usize + 1)
    };
    let mut digits = digits_for(exponent);
    let mut scaled = match u32::try_from(exponent) {
        Ok(e) => scale_down(&value, e / 3 * 3),
        Err(_) => Number::from(x / 10f64.powf(f64::from(exponent.div_euclid(3) * 3))),
    };
    let quantized = exponent < 30 && matches!(scaled.0, Repr::Decimal { .. }) && x != 0.0;
    if quantized && digits >= DECIMAL_DIGITS {
        return Err(invalid_operation());
    }
    let whole = |text: &str| text.bytes().filter(u8::is_ascii_digit).count() - digits;
    let mut text = fixed(&scaled, digits)?;
    if quantized && whole(&text) + digits > DECIMAL_DIGITS {
        return Err(invalid_operation());
    }
    if exponent < 30 && whole(&text) > exponent.rem_euclid(3) as usize + 1 {
        exponent += 1;
        digits = digits_for(exponent);
        if exponent.rem_euclid(3) == 0 {
            scaled = scale_down(&scaled, 3);
        }
        text = fixed(&scaled, digits)?;
    }
    let prefix = if exponent >= 3 {
        ["k", "M", "G", "T", "P", "E", "Z", "Y", "R", "Q"][(exponent / 3 - 1) as usize]
    } else if exponent < 0 {
        ["m", "μ", "n", "p", "f", "a", "z", "y", "r", "q"][((-exponent - 1) / 3) as usize]
    } else {
        ""
    };
    let space = if (unit.is_empty() && prefix.is_empty()) || ["°", "′", "″"].contains(&unit) {
        ""
    } else {
        " "
    };
    Ok(format!("{text}{space}{prefix}{unit}"))
}
