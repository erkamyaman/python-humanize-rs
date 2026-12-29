"""Generates the extra inputs recorded from humanize: every export, every shipped locale, the
options each takes, and arguments of the wrong type. Deterministic: same output on every run.

Usage: python3 gen_inputs.py > inputs.jsonl
"""

from __future__ import annotations

import datetime as dt
import decimal
import fractions
import itertools
import json
import math
import pathlib
import random
import sys

import humanize

rng = random.Random(20261206)
BIG = 2**53

LOCALE_DIR = pathlib.Path(humanize.__file__).parent / "locale"
SHIPPED = sorted(p.name for p in LOCALE_DIR.iterdir() if p.is_dir() and not p.name.startswith("_"))
LOCALES = [None, "en_US", *SHIPPED]
SEPARATED = [None, "de_DE", "fr_FR", "it_IT", "pt_BR", "hu_HU", "lv", "tr_TR", "ru_RU"]
SOME = [None, "de_DE", "fr_FR", "ru_RU", "ar", "ja_JP", "pl_PL", "he_IL"]
NOW = dt.datetime(2023, 11, 14, 22, 13, 20)
OTHER_NOWS = [dt.datetime(2010, 2, 2), dt.datetime(2020, 2, 29, 23, 59, 59, 999999)]


def enc(v):
    if v is None or isinstance(v, bool):
        return v
    if isinstance(v, int):
        return v if -BIG <= v <= BIG else {"$int": str(v)}
    if isinstance(v, float):
        if math.isnan(v):
            return {"$num": "NaN"}
        if math.isinf(v):
            return {"$num": "Infinity" if v > 0 else "-Infinity"}
        if v == 0 and math.copysign(1, v) < 0:
            return {"$num": "-0"}
        return {"$float": repr(v)} if v.is_integer() else v
    if isinstance(v, str):
        return v
    if isinstance(v, list):
        return [enc(x) for x in v]
    if isinstance(v, tuple):
        return {"$tuple": [enc(x) for x in v]}
    if isinstance(v, dt.datetime):
        return {"$datetime": v.isoformat()}
    if isinstance(v, dt.date):
        return {"$date": v.isoformat()}
    if isinstance(v, dt.timedelta):
        return {"$timedelta": [v.days, v.seconds, v.microseconds]}
    if isinstance(v, decimal.Decimal):
        return {"$decimal": str(v)}
    if isinstance(v, fractions.Fraction):
        return {"$fraction": [str(v.numerator), str(v.denominator)]}
    if isinstance(v, range):
        return {"$range": [str(v.start), str(v.stop), str(v.step)]}
    if isinstance(v, bytes):
        return {"$bytes": list(v)}
    if isinstance(v, dict):
        return {k: enc(x) for k, x in v.items()}
    raise TypeError(type(v))


seen = set()


def case(fn, *args, **kwargs):
    line = {"fn": fn, "args": [enc(a) for a in args]}
    if kwargs:
        line["kwargs"] = {k: enc(v) for k, v in kwargs.items()}
    text = json.dumps(line, ensure_ascii=False, sort_keys=True)
    if text not in seen:
        seen.add(text)
        sys.stdout.write(text + "\n")


INTS = [0, 1, -1, 2, 3, 4, 5, 9, 10, 11, 12, 13, 14, 20, 21, 22, 23, 99, 100, 101, 102, 103,
        104, 110, 111, 112, 113, 999, 1000, 1001, 1234, 9999, 12345, 99999, 100000, 999999,
        1000000, 1200000, 1234567, 999499999, 999500000, 999950000, 10**9, 1_200_000_000,
        10**12, 10**15, 2**53, 2**53 + 1, 10**18, 2**63, 10**21, 10**24 - 1, 10**24, 10**27,
        10**30, 10**33 - 1, 10**33, 8.1e33.__int__(), 10**99, 10**100, 10**100 + 1, 10**101,
        10**120, 10**309, -1000, -1234567, -(10**24), -(10**100)]
FLOATS = [0.0, -0.0, 0.1, 0.25, 0.5, 0.75, 1.0, 1.5, 2.5, 3.5, -1.5, -2.5, 0.333333333,
          2 / 3, 1 / 7, 3.141592653589793, 1e-10, 1e-5, 0.001, 0.05, 0.95, 0.999, 1.999, 9.95,
          99.95, 999.95, 1000.0, 1234.5678, 1234.5454545, 14308.40, 1e6, 1.25e6, 1.2e9, 1e15,
          1e16, 1e21, 1e22, 1.5e300, 1.7976931348623157e308, 5e-324, -1234.5,
          float("nan"), float("inf"), float("-inf")]
STRINGS = ["1000", "1,000", "1.000", "1000.5", "1.000,5", "1 000", "-1000", "+5", " 12 ", "1e3",
           "1_000", "0x10", "abc", "", "nan", "inf", "-inf", "Infinity", "1.5", "0.5", "١٢٣",
           "12345678901234567890", "1,234,567.89", "14308.40", "None", "1.", ".5", "1e400"]
OTHER = [None, True, False, [1, 2, 3], {"a": 1}, decimal.Decimal("1.1"),
         decimal.Decimal("1234567.891"), decimal.Decimal("NaN"), fractions.Fraction(1, 3),
         fractions.Fraction(-7, 2), (1, 2)]
NUMS = INTS + FLOATS + STRINGS + OTHER
PRINTF = [None, "%.1f", "%.0f", "%.2f", "%0.3f", "%.10f", "%d", "%i", "%s", "%r", "%.1e",
          "%E", "%g", "%.3G", "%5.1f", "%-8.2f!", "%+.1f", "% .1f", "%08.2f", "%#.0f",
          "%.1f%%", "%x", "%c", "%q", "%", "%.1f %d", "plain", "%(x)s", "%*.1f", "%.*f",
          "%.1F", "%u", "%a"]


def gen_i18n():
    for loc in LOCALES + ["xx_XX", "fr", "de", "", "en", "english", "de_DE.UTF-8", 5, ["fr_FR"]]:
        case("activate", loc)
    for loc in LOCALES + ["xx_XX"]:
        case("thousands_separator", loc)
        case("decimal_separator", loc)


def gen_ordinal():
    for loc in LOCALES:
        for v in range(0, 125):
            for g in (None, "female"):
                case("ordinal", loc, v, g)
    for loc in SOME:
        for v in NUMS:
            case("ordinal", loc, v)
        for g in ("male", "female", "neuter", "", 1):
            case("ordinal", loc, 3, g)


def gen_intcomma():
    for loc in SEPARATED:
        for v in NUMS:
            for nd in (None, 0, 1, 2, 3):
                case("intcomma", loc, v, nd)
        for v in (1234.5, 1234567, "1234567.125", -0.5):
            for nd in (-1, 2.5, "2", 10, 20, 330):
                case("intcomma", loc, v, nd)


def gen_intword():
    for loc in LOCALES:
        for v in (999, 1000, 12400, 1_000_000, 1_200_000, 2_500_000_000, 10**12 * 3, 10**33,
                  10**100, -(10**6) * 7, "1000000"):
            case("intword", loc, v)
    for loc in SOME:
        for v in NUMS:
            case("intword", loc, v)
    for v in INTS + FLOATS[:30] + ["1234000", "12.5"]:
        for f in PRINTF:
            case("intword", None, v, f)
    for k in range(3, 34, 3):
        for m in (1, 999_949, 999_950, 999_999, 1_000_000):
            case("intword", None, m * 10 ** (k - 3) - 1)
            case("intword", None, m * 10 ** (k - 3))


def gen_apnumber():
    for loc in LOCALES:
        for v in range(-2, 12):
            case("apnumber", loc, v)
        case("apnumber", loc, "7")
    for v in NUMS:
        case("apnumber", None, v)


def gen_fractional():
    vals = NUMS + [1 / 3, 2 / 3, 1.25, -1.25, 0.3, 0.1 + 0.2, 1 / 999, 1 / 1001, 7.0 / 1000,
                   123.456, -0.0001, 1e20 + 0.5, 4.5e15, 0.5 + 2**-30]
    for v in vals:
        case("fractional", v)
    for _ in range(400):
        case("fractional", round(rng.uniform(-50, 50), rng.randint(0, 6)))


def gen_scientific():
    for v in NUMS + [123.456, 0.000123, -987654.321, 1e-300]:
        for p in (None, 0, 1, 2, 3, 5, 10):
            case("scientific", v, p)
    for p in (-1, 2.7, "3", None, 100):
        case("scientific", 1234.5, p)


def gen_clamp():
    values = [0.0001, 0.009, 0.5, 0.995, 1, 1.0, 1.5, 99.4, 100, 100.5, -5, 0, 5, 1e20, 123456,
              float("nan"), float("inf"), float("-inf"), None]
    formats = [None, "{:}", "{}", "{:.0%}", "{:.2f}", "{:.1%}", "{0:.2f} units", "{:,}",
               "{:,.2f}", "{:e}", "{:g}", "{:.3g}", "{:>8.2f}", "{:<8}|", "{:^9.1f}", "{:+}",
               "{: }", "{:08.3f}", "{!r}", "{!s:>6}", "{:d}", "{:x}", "{:n}", "{:_}", "{:%}",
               "{}{}", "{x}", "{", "}", "{{}}", "{0}-{0}", "{:.{}f}", "{:E}", "{:#.0f}", 5]
    for v in values:
        for f in formats:
            case("clamp", v, f)
    for v in values:
        for floor, ceil in itertools.product((None, 0.01, 1, 0), (None, 0.99, 100, 1)):
            case("clamp", v, "{:.2f}", floor, ceil)
            case("clamp", v, None, floor, ceil, "under ", "over ")
    case("clamp", 5, "{:}", 10, None, None, None)
    case("clamp", 5, "{:}", None, 1, 1, 2)
    case("clamp", "5", "{:}")


def gen_metric():
    vals = [0, 0.0, 1, -1, 1.5, 999, 999.5, 999.9999, 1000, 1500, 1e3, 2.2e6, 220_000_000,
            1e-3, 0.0015, 1e-31, 1e-30, 9.995e-30, 1e30, 9.9995e32, 1e33, 1e40, 123.456789,
            -0.000_045_6, 2**64, 10**40, float("nan"), float("inf"), float("-inf"), 5e-324]
    for _ in range(300):
        vals.append(round(rng.uniform(-1, 1) * 10 ** rng.randint(-32, 34), rng.randint(0, 8)))
    for v in vals:
        for u in (None, "", "V", "°", "′", "″", "Hz"):
            case("metric", v, u)
        for p in (1, 2, 4, 6, 0):
            case("metric", v, "m", p)
    for bad in (None, "1", [1], True):
        case("metric", bad)


def gen_naturalsize():
    vals = [0, 1, -1, 2, 10, 999, 1000, 1023, 1024, 1025, 3000, 999_999, 1e6, 1_000_000_000,
            10**12, 10**15, 10**18, 10**21, 10**24, 10**27, 10**30, 10**33, 10**40, 1.5, 0.5,
            -1500, -1024, 1023.95 * 1024, 999.95 * 1000, 1024**3 * 1023.99, "1000", "1,000",
            "abc", None, float("nan"), float("inf"), 10**400, True]
    for loc in SOME:
        for v in vals:
            for binary, gnu in itertools.product((None, True), (None, True)):
                case("naturalsize", loc, v, binary, gnu)
    for loc in LOCALES:
        for v in (1, 300, 3000, 3_000_000, 1024**2):
            case("naturalsize", loc, v)
            case("naturalsize", loc, v, True)
    for v in vals:
        for f in PRINTF:
            case("naturalsize", None, v, None, None, f)
            case("naturalsize", None, v, None, True, f)


def gen_natural_list():
    items = [[], ["one"], ["one", "two"], ["a", "b", "c"], [1, 2.5, None, True], ["", ""],
             [1.0, -0.0, 1e21, 1e16, 1e-5], ["ü", "日本", "🙂"], list(range(10)), [[1], (2,)],
             [10**30, decimal.Decimal("1.50"), fractions.Fraction(1, 3)],
             [dt.date(2020, 1, 2), dt.timedelta(days=1, seconds=5)], "abc", (1, 2)]
    for it in items:
        case("natural_list", it)


def deltas():
    out = [dt.timedelta(0), dt.timedelta(microseconds=1), dt.timedelta(microseconds=999),
           dt.timedelta(microseconds=1000), dt.timedelta(microseconds=4500),
           dt.timedelta(microseconds=101943), dt.timedelta(microseconds=999999),
           dt.timedelta(seconds=1), dt.timedelta(seconds=1, microseconds=337000),
           dt.timedelta(seconds=30), dt.timedelta(seconds=59), dt.timedelta(seconds=60),
           dt.timedelta(seconds=89), dt.timedelta(seconds=90), dt.timedelta(seconds=150),
           dt.timedelta(seconds=3569), dt.timedelta(seconds=3570), dt.timedelta(hours=1),
           dt.timedelta(hours=1, minutes=30), dt.timedelta(hours=23, minutes=29),
           dt.timedelta(hours=23, minutes=30), dt.timedelta(days=1), dt.timedelta(days=1.5),
           dt.timedelta(days=2), dt.timedelta(days=15), dt.timedelta(days=16),
           dt.timedelta(days=30), dt.timedelta(days=31), dt.timedelta(days=45),
           dt.timedelta(days=46), dt.timedelta(days=200), dt.timedelta(days=350),
           dt.timedelta(days=364), dt.timedelta(days=365), dt.timedelta(days=366),
           dt.timedelta(days=380), dt.timedelta(days=500), dt.timedelta(days=700),
           dt.timedelta(days=730), dt.timedelta(days=1095), dt.timedelta(days=3650),
           dt.timedelta(days=365 * 1001), dt.timedelta(days=999_999_999),
           dt.timedelta(days=-1), dt.timedelta(seconds=-30), dt.timedelta(days=-400),
           dt.timedelta(days=-999_999_999), dt.timedelta(days=4, hours=5, minutes=6, seconds=7,
                                                         milliseconds=8, microseconds=9)]
    for _ in range(150):
        out.append(dt.timedelta(seconds=rng.choice([1, 60, 3600, 86400, 86400 * 400])
                                * rng.random() * rng.choice([1, 1, 3, 10])))
    return out


SECS = [0, 1, 1.4, 1.5, 2.5, 0.000001, 0.0004, 0.004, 0.101943, 59, 60, 61, 3600, 86400,
        86400 * 365, 31557600.0, 1e10, -60, "10", "abc", None, float("nan"), float("inf"), 1e20,
        10**30, decimal.Decimal("1.5"), True, [1]]
UNITS = [None, "seconds", "milliseconds", "microseconds", "SECONDS", "minutes", "bogus"]


def gen_naturaldelta():
    ds = deltas()
    for loc in LOCALES:
        for d in ds[:44:3]:
            case("naturaldelta", loc, d)
        for d in (dt.timedelta(seconds=5), dt.timedelta(minutes=5), dt.timedelta(hours=5),
                  dt.timedelta(days=5), dt.timedelta(days=100), dt.timedelta(days=400),
                  dt.timedelta(days=800), dt.timedelta(days=365 * 25)):
            case("naturaldelta", loc, d)
            case("naturaldelta", loc, d, False)
    for d in ds + SECS:
        for months in (None, False):
            for unit in UNITS:
                case("naturaldelta", None, d, months, unit)


def datetimes_around(now):
    out = []
    for d in deltas()[:47]:
        for v in (lambda: now - d, lambda: now + d):
            try:
                out.append(v())
            except OverflowError:
                pass
    tz = dt.timezone
    for off in (0, 1, -5, 14, -12):
        zone = tz(dt.timedelta(hours=off))
        out.append(now.replace(tzinfo=zone))
        out.append((now - dt.timedelta(hours=3)).replace(tzinfo=zone))
        out.append((now + dt.timedelta(days=1)).replace(tzinfo=zone))
    out.append(now.replace(tzinfo=tz(dt.timedelta(hours=5, minutes=30))))
    return out


def gen_naturaltime():
    nows = [NOW, *OTHER_NOWS]
    for loc in LOCALES:
        for d in (dt.timedelta(seconds=30), dt.timedelta(minutes=5), dt.timedelta(hours=2),
                  dt.timedelta(days=3), dt.timedelta(days=60), dt.timedelta(days=500)):
            case("naturaltime", loc, NOW, NOW - d)
            case("naturaltime", loc, NOW, NOW + d)
        case("naturaltime", loc, NOW, NOW)
    for now in nows:
        for v in datetimes_around(now):
            case("naturaltime", None, now, v)
            case("naturaltime", None, now, v, True)
    for v in deltas() + SECS:
        for future in (None, True):
            case("naturaltime", None, NOW, v, future)
    for v in (NOW - dt.timedelta(days=45), NOW - dt.timedelta(microseconds=500),
              NOW + dt.timedelta(days=400)):
        for months, unit in itertools.product((None, False), UNITS):
            case("naturaltime", None, NOW, v, None, months, unit)
    whens = [None, NOW - dt.timedelta(hours=1), NOW + dt.timedelta(days=2),
             NOW.replace(tzinfo=dt.timezone(dt.timedelta(hours=3))), "2020-01-01"]
    for when in whens:
        for v in (NOW, NOW - dt.timedelta(minutes=10), dt.timedelta(hours=3), 7200, "x"):
            case("naturaltime", None, NOW, v, None, None, None, when)
    for bad in ("2023-11-14T22:13:20", None, dt.date(2023, 11, 14)):
        case("naturaltime", None, bad, 5)


STRFTIME = [None, "%b %d", "%b %d %Y", "%Y-%m-%d", "%d/%m/%y", "%A %d %B %Y", "%a %b %d",
            "%j", "%U %W %w", "%u %V %G", "%H:%M:%S.%f", "%I %p", "%c", "%x", "%X", "%%",
            "%z|%Z", "plain", "", "%B", "%m%d%Y%%%a"]


def dates_around(today):
    out = []
    for k in (-800, -400, -365, -153, -152, -151, -31, -2, -1, 0, 1, 2, 31, 151, 152, 153,
              365, 400, 800, 3000):
        out.append(today + dt.timedelta(days=k))
    return out


def gen_naturalday():
    nows = [NOW, *OTHER_NOWS]
    tz = dt.timezone
    for fn in ("naturalday", "naturaldate"):
        for loc in LOCALES:
            for d in (-1, 0, 1, 5, 400):
                case(fn, loc, NOW, NOW.date() + dt.timedelta(days=d))
        for now in nows:
            today = now.date()
            for d in dates_around(today):
                case(fn, None, now, d)
                case(fn, None, now, dt.datetime.combine(d, dt.time(23, 30)))
            for off in (-12, -3, 0, 2, 14):
                for h in (0, 12, 23):
                    v = dt.datetime.combine(today, dt.time(h)).replace(tzinfo=tz(dt.timedelta(hours=off)))
                    case(fn, None, now, v)
        for bad in (None, "2023-11-14", 5, [2023, 11, 14], dt.timedelta(days=1),
                    {"$object": "FakeDate", "attrs": {"year": 2023, "month": 11, "day": 15}},
                    {"$object": "FakeDate", "attrs": {"year": 2023, "month": 13, "day": 1}},
                    {"$object": "FakeDate", "attrs": {"year": 99999, "month": 1, "day": 1}}):
            case(fn, None, NOW, bad)
    for f in STRFTIME:
        for d in (dt.date(2023, 3, 5), dt.date(2024, 12, 30), dt.date(1999, 1, 1),
                  dt.datetime(2023, 7, 9, 15, 4, 5, 123456),
                  dt.datetime(2021, 1, 3, 8, tzinfo=dt.timezone(dt.timedelta(hours=-4)))):
            case("naturalday", None, NOW, d, f)


def gen_precisedelta():
    ds = deltas()
    for loc in LOCALES:
        for d in (dt.timedelta(days=400, hours=3, minutes=2, seconds=1),
                  dt.timedelta(seconds=1, microseconds=500000), dt.timedelta(days=2),
                  dt.timedelta(hours=1, minutes=1)):
            case("precisedelta", loc, NOW, d)
            case("precisedelta", loc, NOW, d, "microseconds")
    for d in ds + SECS:
        for unit in ("seconds", "microseconds", "milliseconds", "minutes", "hours", "days",
                     "months", "years"):
            case("precisedelta", None, NOW, d, unit)
    sup = [None, [], ["days"], ["seconds"], ["months", "days"], ["hours", "minutes"],
           ["years", "months", "days", "hours", "minutes", "seconds"], ["bogus"], "days",
           ["milliseconds", "microseconds"]]
    for d in ds[:50:4]:
        for unit in ("seconds", "minutes", "microseconds", "years"):
            for s in sup:
                case("precisedelta", None, NOW, d, unit, s)
    for d in ds[:50:6]:
        for f in PRINTF:
            case("precisedelta", None, NOW, d, "minutes", None, f)
    for unit in (None, "bogus", "SECONDS", 5):
        case("precisedelta", None, NOW, 3600.5, unit)


DECIMALS = [decimal.Decimal(s) for s in (
    "0", "-0", "0.00", "0E+5", "1", "-1", "1.0", "1.5", "2.675", "-2.675", "62.85", "9.995",
    "99.95", "999.5", "999.95", "1234.50", "-1234567.125", "999999.95", "1E+5", "1E+15",
    "1.10E+21", "9.995E+32", "1E+33", "2.5000000000000000000001", "1234567890.12345678901234567",
    "12345678901234567890123456789012345", "1E+400", "-1E+400", "NaN", "-NaN", "Infinity",
    "-Infinity")]
SMALL_DECIMALS = [decimal.Decimal(s) for s in (
    "0.5", "-0.5", "0.995", "0.0001", "-0.004", "1.10E-7", "5E-324", "1E-400")]
FRACTIONS = [fractions.Fraction(n, d) for n, d in (
    (0, 1), (1, 1), (5, 1), (-3, 1), (1, 2), (1, 3), (-7, 2), (22, 7), (1, 8), (-1, 1000),
    (107, 40), (1257, 20), (1999, 2), (1999, 200), (123456789, 1000), (10**12, 7),
    (-(10**40), 3), (1, 10**40), (10**33, 1), (10**400, 1), (-(10**400), 7))]
TINY = [fractions.Fraction(n, 10**d) for n, d in (
    (1, 400), (49745526737263427951, 328), (22250738585072014, 324), (5, 324), (3, 324),
    (74109846876186981626485318930233205854758970392148714663837852375101326090531312779794975455,
     415), (247032822920623272088284396434110686182, 362))]
EXACT = DECIMALS + SMALL_DECIMALS + FRACTIONS


def gen_exact_metric():
    for v in DECIMALS + FRACTIONS:
        for p in (None, 1, 2, 4, 6, 0, -1, -4):
            case("metric", v, "V", p)
    for v in (decimal.Decimal("1.5"), decimal.Decimal("-1234567.125"), fractions.Fraction(22, 7)):
        for p in (27, 28, 29, 30, 31, 40, 2.7, True, float("nan"), float("inf")):
            case("metric", v, "", p)
    for v in (0, 5, 100, 999.5, 1500, 1e33, 1e-31, -2.5e-7):
        for p in (-1, -2, -5, 0.5, -1.5, 2.7, True, float("nan"), float("inf"), 1e21, 29, 40):
            case("metric", v, "V", p)
    for v in (10**309, 10**400, -(10**400)):
        for p in (None, 0, 5):
            case("metric", v, "", p)


def gen_exact_clamp():
    formats = ["{}", "{:.2f}", "{:.0f}", "{:.3g}", "{:.2e}", "{:.3}", "{:,}", "{:_}", "{:_.2f}",
               "{:,.2f}", "{:.1%}", "{:%}", "{:f}", "{:F}", "{:e}", "{:E}", "{:g}", "{:G}",
               "{:n}", "{:d}", "{:x}", "{:s}", "{:c}", "{:q}", "{:#.0f}", "{:#.3g}", "{:z.1f}",
               "{:+.2f}", "{: .2f}", "{:012.2f}", "{:012,.2f}", "{:012}", "{:<12.2f}|",
               "{:^12}|", "{:*^12.1f}", "{:0=12.1f}", "{:=+12.1f}", "{:<012.2f}", "{:.20e}",
               "{:.30f}", "{:.30g}", "{:.0e}", "{:.0g}", "{!r}", "{!s:>9}", "{0.real}",
               "{0.imag}", "{0.numerator}", "{0.denominator}", "{0.foo}", "{0[0]}", "{:d}}"]
    for v in EXACT:
        for f in formats:
            case("clamp", v, f)
    limits = [None, 1, 2.5, decimal.Decimal("2.68"), fractions.Fraction(5, 2), 10**400]
    for v in (decimal.Decimal("2.675"), fractions.Fraction(107, 40), 2.675, 3, 10**400):
        for floor, ceil in itertools.product(limits, limits):
            case("clamp", v, "{:.2f}", floor, ceil)
            case("clamp", v, None, floor, ceil)
    for v in (5, 1.5, 10**400, decimal.Decimal("2.675"), fractions.Fraction(22, 7)):
        for f in ("{:.\u0662f}", "{:\uff15_}", "{:+\uff15}", "{\uff15}", "{:.3\uff15}", "{:0\u0668.1f}",
                  "{:,\u0000}", "{:\u0000}", "{0.real\t}", "{0.a\u200bb}", "{0.real:.1f}", "{:.}"):
            case("clamp", v, f)
        case("clamp", v, "{:.2f}", "", 10)
        case("clamp", v, "{:.2f}", 1, "x")
    for v in (5, 1.5):
        for f in ("{:.1000000000000000000f}", "{:.99999999999999999999f}", "{:99999999999999999999}"):
            case("clamp", v, f)


def gen_exact_text():
    for v in EXACT + TINY:
        case("ordinal", None, v)
        case("apnumber", None, v)
        case("fractional", v)
        case("naturaldelta", None, v)
        case("naturaltime", None, NOW, v)
        case("precisedelta", None, NOW, v)
        for p in (None, 0, 1, 17, 30):
            case("scientific", v, p)
        for loc in (None, "de_DE", "lv"):
            case("intword", loc, v)
            case("naturalsize", loc, v)
            for nd in (None, 0, 1, 2, 30, -1):
                case("intcomma", loc, v, nd)
    for v in (1.5, 1234567, 10**400, decimal.Decimal("1234.5"), fractions.Fraction(22, 7)):
        for nd in (True, False, "2", "05", "\u0662", "x", "", 2.5, decimal.Decimal(2)):
            case("intcomma", None, v, nd)
    for unit in (None, "milliseconds", "microseconds"):
        for v in (decimal.Decimal("0.0015"), decimal.Decimal("90.5"), fractions.Fraction(3, 2000)):
            case("naturaldelta", None, v, None, unit)
            case("naturaltime", None, NOW, v, None, None, unit)
    for v in ("\u0665", "1_000", " 12 ", "\u0661\u0662\u0663", "1.5", "1__0", ""):
        case("naturaldelta", None, v)


def gen_long_formats():
    exact = (decimal.Decimal("1.5"), fractions.Fraction(3, 2))
    for v in (1.5, 1500):
        case("naturalsize", None, v, None, None, "%.70000f")
        case("intword", None, v, "%.70000f")
        case("scientific", v, 70000)
        case("clamp", v, "{:.70000f}")
        case("clamp", v, "{:>70000}")
        case("intcomma", None, v, 70000)
        case("metric", v, "", 70000)
        case("precisedelta", None, NOW, v, None, None, "%.70000f")
    for v in exact:
        case("clamp", v, "{:.70000f}")
        case("intcomma", None, v, 4299)
        case("intcomma", None, v, 4400)
        case("metric", v, "", 4299)
        case("metric", v, "", 4400)
    for f in ("%.1000000000000000000f", "%9223372036854775808f", "%99999999999999999999.1f",
              "%.99999999999999999999f"):
        case("naturalsize", None, 1500, None, None, f)
        case("intword", None, 1500, f)
        case("precisedelta", None, NOW, 90, None, None, f)
    for n in (10**18, 2**63):
        for v in (1.5, 1500):
            case("intcomma", None, v, n)
            case("scientific", v, n)
        case("metric", 1.5, "", n)


def gen_read_back():
    formats = ["%.1fe999", "-%.1fe999", "nan%.0s", "inf%.0s", "%.1f\x1c", "\x1c%.1f", "%.1f\u061c",
               "\uff15%u", "\u0663%.1e", "%.1f\u0665", "%.0f_1", "%.0fe5", "1%.1f", " %.1f ", "-%.1f",
               "%.1f\u200b", "%.1f\xa0", "%.14E", "-%.14E_1", "%.1s", "%5.3s|", "%r!", "%.20i"]
    for f in formats:
        for v in (0, 1500, 1_000_000, -2_500_000, 1e40):
            case("intword", None, v, f)
            case("naturalsize", None, v, None, None, f)
        for d in (dt.timedelta(seconds=90), dt.timedelta(seconds=1, microseconds=500000), 3600):
            case("precisedelta", None, NOW, d, None, None, f)
    for loc in ("ru_RU", "ar", "lv", "pl_PL", "fr_FR", "de_DE"):
        for v in (779325.00926, -779325.00926, -3374578296463996604900451884176618139119):
            for f in ("%.14E", "-%.14E", "-%.18E_1", "%.0f", "-%.0f"):
                case("intword", loc, v, f)


def gen_date_formats():
    days = [dt.date(2023, 3, 5), dt.date(2024, 12, 30), dt.date(2012, 2, 29), dt.date(1000, 1, 1),
            dt.date(9999, 12, 31), dt.datetime(2023, 7, 9, 15, 4, 5, 123456),
            dt.datetime(2023, 11, 5, 0, 9, 8), dt.datetime(2021, 1, 3, 12, 0, 1),
            dt.datetime(2021, 1, 3, 8, tzinfo=dt.timezone(dt.timedelta(hours=-4))),
            dt.datetime(2020, 10, 9, 9, 9, 9, tzinfo=dt.timezone.utc),
            dt.datetime(2020, 10, 9, tzinfo=dt.timezone(dt.timedelta(hours=5, minutes=30, seconds=15)))]
    formats = ["%-d %B", "%-d %b %Y", "%-d. %B %Y", "%-m/%-d/%Y", "%-d.%-m.", "%a, %-d %b", "%F",
               "%D", "%h", "%h %e", "%-I:%M %p", "%-I %p", "%-H:%M", "%R", "%T", "%r", "%k|%l",
               "%-k|%-l|%0k|%0l", "%C", "%g|%G", "%e|%-e|%0e", "%_d|%_m|%_H|%_I|%_M|%_S",
               "%-M|%-S|%-j", "%_j|%0j|%j", "%-U|%-W|%-V", "%_U|%_W|%_V", "%0d|%0m|%0H",
               "%-u|%-w|%u|%w", "%n%t|", "%:z|%z|%Z", "%Ec", "%EC|%Ex|%EX|%Ey|%EY",
               "%Od|%Oe|%Om|%OH|%OI|%OM|%OS", "%Ou|%OU|%OV|%Ow|%OW|%Oy", "%-d%%", "%%-d", "100%%",
               "%-Z|%_Z|%0Z|%OZ|%EZ|", "%-z|%0z|%_z|%Oz|%Ez|", "%Ob|%Oh|%OB",
               "%Oj|%Ok|%Ol|%OC|%Og|%OG", "%On%Ot|%ER|%OR|%OT|%Er|%Eu|%Ep"]
    for f in formats:
        for d in days:
            case("naturalday", None, NOW, d, f)
        case("naturalday", None, NOW, NOW.date(), f)
        case("naturalday", "de_DE", NOW, days[0], f)
    for d in days:
        if d.year > 1901:
            case("naturalday", None, NOW, d, "%s|%-s|%_s|%Os|%Es")
    for f in (0, 5, 1.5, [], True):
        for d in (-1, 0, 1, 2):
            case("naturalday", None, NOW, NOW.date() + dt.timedelta(days=d), f)
            case("naturalday", "nb", NOW, NOW.date() + dt.timedelta(days=d), f)


def gen_local_clock():
    utc = NOW.replace(tzinfo=dt.timezone.utc)
    ago = [dt.timedelta(minutes=5), dt.timedelta(hours=3), dt.timedelta(days=2),
           dt.timedelta(minutes=-5), dt.timedelta(hours=-20)]
    for off in (None, 0, -18000, 10800, 19800, -34200, 50400, -43200, 20715, 86399, -86399):
        zone = dt.timezone(dt.timedelta(seconds=off or 0))
        local = utc.astimezone(zone).replace(tzinfo=None)
        for d in ago:
            for v in (local - d, utc - d, (utc - d).astimezone(zone), d):
                case("naturaltime", None, local, v, None, None, None, None, off)
                for when in (local, utc, utc.astimezone(zone) - dt.timedelta(hours=1)):
                    case("naturaltime", None, local, v, None, None, None, when, off)
        case("naturaltime", "fr_FR", local, local - ago[0], None, None, None, None, off)
        case("naturaltime", None, local, 90, None, None, None, local.date(), off)
        case("naturalday", None, local, dt.date(2023, 3, 5), "%s", off)
        for d in (-200, -1, 0, 1, 2):
            day = local.date() + dt.timedelta(days=d)
            late = dt.datetime.combine(day, dt.time(23, 45))
            for v in (day, late, late.replace(tzinfo=dt.timezone.utc), late.replace(tzinfo=zone)):
                case("naturalday", None, local, v, None, off)
                case("naturaldate", None, local, v, off)
    for bad in (86400, -86400, True, "3600", 1.5):
        case("naturaltime", None, NOW, 5, None, None, None, None, bad)
        case("naturalday", None, NOW, NOW.date(), None, bad)
        case("naturaldate", None, NOW, NOW.date(), bad)


def gen_whens():
    dates = [dt.date(2020, 1, 1), NOW.date(), dt.date(9999, 12, 31)]
    for when in dates:
        for v in (5, 90.5, dt.timedelta(days=2), NOW, NOW.replace(tzinfo=dt.timezone.utc), "x"):
            case("naturaltime", None, NOW, v, None, None, None, when)
    for h in (0, 1, 12, 23):
        for off in (0, 3, -5):
            zone = dt.timezone(dt.timedelta(hours=off))
            case("naturaltime", None, NOW, dt.datetime(1, 1, 1, h, tzinfo=zone))
            case("naturaltime", None, NOW, dt.datetime(1, 1, 2, h, tzinfo=zone))
            case("naturaltime", None, NOW, dt.datetime(9999, 12, 31, h, tzinfo=zone))


def gen_odd_units():
    units = ["Minutes", "DAYS", "days", "Years", "hours", "months", "se\u200dconds", "days\u200b",
             "\u0378", "\U0001f642", "sec onds", "\x1c", "it's", 'say "days"', "\u00df", ""]
    for unit in units:
        for v in (1.5, dt.timedelta(days=2), "x", float("nan")):
            case("naturaldelta", None, v, None, unit)
            case("naturaltime", None, NOW, v, None, None, unit)
            case("precisedelta", None, NOW, v, unit)
    everything = ["years", "months", "days", "hours", "minutes", "seconds"]
    for d in (dt.timedelta(days=15), dt.timedelta(days=999_999_999), dt.timedelta(0)):
        for unit in ("years", "bogus"):
            for f in (-1, 5, [], None, "%d", "%q", "%.1f"):
                case("precisedelta", None, NOW, d, unit, everything, f)
        for f in ([], None, "%d", "%q", "%.1f"):
            case("precisedelta", None, NOW, d, "milliseconds", everything, f)


def gen_examples():
    case("intcomma", None, 995546687308442.25)
    case("natural_list", [995546687308442.25])
    for v in (10**100 - 1, 10**100 - 10**85, -(10**100 - 1)):
        case("intword", None, v)
    for v in (1234, -1234, 1234.5, float("inf")):
        case("clamp", v, "{:08,}")
    for v in (-3, -11, -12, -21, -112, -113):
        case("ordinal", None, v)
    for v in (decimal.Decimal("1.10"), decimal.Decimal("-0")):
        for nd in (None, 2):
            case("intcomma", None, v, nd)
    case("intcomma", "de_DE", "1234567.125", 2)
    for v in (True, False):
        for f in (None, "{}", "{:d}", "{:.2f}", "{!s}", "{:>6}"):
            case("clamp", v, f)
    for v in (1.5e-6, 2.5e-6, 3.5e-6, 1e14, -1e14, 1e20):
        case("naturaldelta", None, v, None, "microseconds")
        case("naturaltime", None, NOW, v, None, None, "microseconds")
        case("precisedelta", None, NOW, v, "microseconds")
    case("naturaldelta", None, "abc", None, "bogus")
    case("naturaltime", None, NOW, "abc", None, None, "bogus")
    case("precisedelta", None, NOW, "abc", "bogus")
    for loc in ("fr", "iw", "fran\u00e7ais", "ar_SA.UTF-8", "german", "german.iso88591", "zh_cn.big5",
                "nb_NO", "de@euro", "fr_CA", "./fr_FR", "xx/../fr_FR", "fr_FR/../de_DE", "C",
                "POSIX", "", "english"):
        case("activate", loc)
        case("thousands_separator", loc)
        case("decimal_separator", loc)
        case("intword", loc, 1_200_000)
        case("naturalsize", loc, 3_000_000)


def gen_other_lists():
    for v in (range(1, 4), range(0), range(5), range(10, 0, -3), b"ab", b"", b"a", bytes([0, 255, 7])):
        case("natural_list", v)


def gen_nan_limits():
    nan = float("nan")
    values = (decimal.Decimal("2.675"), decimal.Decimal(-1), fractions.Fraction(22, 7), 2.675, 3)
    for v in values:
        for f in (None, "{:.2f}", "{:q}", "{0.foo}", -1):
            for floor, ceil in ((nan, None), (None, nan), (nan, 1), (1, nan), (nan, "0"), ("0", nan)):
                case("clamp", v, f, floor, ceil)
        for f in ("{0[0]x}", "{0[0].real}", "{0.real[0]x}", "{0.foo[0]x}", "{0[0", "{0[]x}"):
            case("clamp", v, f)
    for f in (0, 1.5, True, [], {"a": 1}):
        for v in (nan, float("inf"), 0, 1500):
            case("naturalsize", None, v, None, None, f)


def gen_reported():
    before = NOW - dt.timedelta(microseconds=500)
    case("natural_list", range(3))
    case("metric", decimal.Decimal("2.675"))
    case("metric", fractions.Fraction(2675, 1000))
    case("metric", 5, "", -1)
    case("metric", 100, "", float("nan"))
    case("metric", 100, "", 1e21)
    case("metric", 1e-31, "V", 1e21)
    case("naturalday", None, NOW, dt.date(2023, 3, 5), "%-m/%Y")
    case("naturalsize", None, 1025, None, None, "\uff15%u")
    case("naturalsize", None, 1500, None, None, 5)
    case("naturalsize", None, -1500, None, True, [])
    case("intword", None, 99999, "\u0663%.1e")
    case("intword", None, 1000, "nan%.0s")
    case("intword", None, 1000, "inf%.0s")
    case("intword", None, 1000, "%.1f\x1c")
    case("clamp", -5, "{:\uff15_}")
    case("clamp", 0.0001, "{:,\u0000}")
    case("clamp", 10, "{:+\uff15}")
    case("clamp", 1, "{\uff15}")
    case("clamp", 5, "{0.real\t}", 0.01)
    case("clamp", 0, "{:.3\uff15}")
    case("intcomma", None, 1.5, 3_000_000_000)
    case("intcomma", "lv", decimal.Decimal("1.1"), False)
    case("intcomma", "lv", fractions.Fraction(-7, 2), -3)
    case("naturaldelta", None, 5, None, "Minutes")
    case("naturaldelta", None, 1.5, None, "SEC\u200dNDS")
    case("naturaltime", "zh_CN", NOW, before, None, True, "SECON\u2028S")
    case("precisedelta", None, NOW, 1, "day\u200d")
    case("precisedelta", None, NOW, dt.timedelta(days=999_999_999), "milliseconds", format=[])


for gen in (gen_i18n, gen_ordinal, gen_intcomma, gen_intword, gen_apnumber, gen_fractional,
            gen_scientific, gen_clamp, gen_metric, gen_naturalsize, gen_natural_list,
            gen_naturaldelta, gen_naturaltime, gen_naturalday, gen_precisedelta, gen_exact_metric,
            gen_exact_clamp, gen_exact_text, gen_long_formats, gen_read_back, gen_date_formats,
            gen_local_clock, gen_whens, gen_odd_units, gen_other_lists, gen_examples,
            gen_nan_limits, gen_reported):
    gen()
