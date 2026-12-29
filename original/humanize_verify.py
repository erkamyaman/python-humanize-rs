"""The verification surface for the Rust port: one function per humanize export.

humanize keeps the active locale and reads the clock as global state; here both are arguments.
`locale` is what `humanize.activate` takes (None for English), `now` is the local time a call
sees as the current time, and `local_offset` is how many seconds that clock is ahead of UTC (None
for UTC). An optional argument left out or given as None takes humanize's default; every other
argument is passed through unchanged.
"""

from __future__ import annotations

import contextlib
import datetime as dt
import decimal
import fractions
import os
import types
from time import tzset

from humanize import filesize, i18n, lists, number, time

_MARKERS = {
    "$datetime": lambda v: dt.datetime.fromisoformat(v),
    "$date": lambda v: dt.date.fromisoformat(v),
    "$time": lambda v: dt.time.fromisoformat(v),
    "$timedelta": lambda v: dt.timedelta(days=v[0], seconds=v[1], microseconds=v[2]),
    "$decimal": lambda v: decimal.Decimal(v),
    "$fraction": lambda v: fractions.Fraction(int(v[0]), int(v[1])),
    "$range": lambda v: range(int(v[0]), int(v[1]), int(v[2])),
}

def _dec(v):
    if isinstance(v, list):
        return [_dec(x) for x in v]
    if isinstance(v, tuple):
        return tuple(_dec(x) for x in v)
    if isinstance(v, dict):
        if len(v) == 1:
            ((key, inner),) = v.items()
            if key in _MARKERS:
                return _MARKERS[key](inner)
        if set(v) == {"$object", "attrs"} and isinstance(v["attrs"], dict):
            return types.SimpleNamespace(**_dec(v["attrs"]))
        return {k: _dec(x) for k, x in v.items()}
    return v

def _or(v, default):
    return default if v is None else _dec(v)


@contextlib.contextmanager
def _locale(locale):
    before = getattr(i18n._CURRENT, "locale", None)
    try:
        i18n.activate(locale)
        yield
    finally:
        i18n._CURRENT.locale = before

class _Real(type):
    def __instancecheck__(cls, obj):
        return isinstance(obj, cls.__bases__[0])

    def __subclasscheck__(cls, sub):
        return issubclass(sub, cls.__bases__[0])


@contextlib.contextmanager
def _time_zone(offset):
    before = os.environ.get("TZ")
    sign = "-" if offset >= 0 else "+"
    minutes, seconds = divmod(abs(offset), 60)
    os.environ["TZ"] = f"LOCAL{sign}{minutes // 60}:{minutes % 60:02}:{seconds:02}"
    tzset()
    try:
        yield
    finally:
        if before is None:
            del os.environ["TZ"]
        else:
            os.environ["TZ"] = before
        tzset()


@contextlib.contextmanager
def _clock(now, local_offset=None):
    now = _dec(now)
    if not isinstance(now, dt.datetime) or now.tzinfo is not None:
        msg = "now must be a naive datetime"
        raise TypeError(msg)
    if local_offset is not None:
        if type(local_offset) is not int or abs(local_offset) >= 86400:
            msg = "local_offset must be a whole number of seconds, less than a day"
            raise TypeError(msg)
        with _time_zone(local_offset), _fixed_clock(now, local_offset):
            yield
    elif dt.datetime.now() == now:
        yield
    else:
        with _fixed_clock(now, 0):
            yield


@contextlib.contextmanager
def _fixed_clock(now, offset):
    import _datetime

    base_datetime, base_date = _datetime.datetime, _datetime.date
    fixed = base_datetime(
        now.year, now.month, now.day, now.hour, now.minute, now.second, now.microsecond
    )
    zone = _datetime.timezone(_datetime.timedelta(seconds=offset))

    def current(cls, tz=None):
        if tz is None:
            return fixed
        return fixed.replace(tzinfo=zone).astimezone(tz)

    saved = dt.datetime, dt.date
    dt.datetime = _Real("datetime", (base_datetime,), {
        "now": classmethod(current),
        "today": classmethod(lambda cls: fixed),
        "__module__": "datetime",
    })
    dt.date = _Real("date", (base_date,), {
        "today": classmethod(lambda cls: fixed.date()),
        "__module__": "datetime",
    })
    try:
        yield
    finally:
        dt.datetime, dt.date = saved


def activate(locale):
    """True when humanize can activate `locale`; raises what `humanize.activate` raises."""
    with _locale(_dec(locale)):
        return True

def thousands_separator(locale):
    with _locale(_dec(locale)):
        return i18n.thousands_separator()

def decimal_separator(locale):
    with _locale(_dec(locale)):
        return i18n.decimal_separator()

def naturalsize(locale, value, binary=None, gnu=None, format=None):
    with _locale(_dec(locale)):
        return filesize.naturalsize(
            _dec(value), _or(binary, False), _or(gnu, False), _or(format, "%.1f")
        )

def natural_list(items):
    return lists.natural_list(_dec(items))

def ordinal(locale, value, gender=None):
    with _locale(_dec(locale)):
        return number.ordinal(_dec(value), _or(gender, "male"))

def intcomma(locale, value, ndigits=None):
    with _locale(_dec(locale)):
        return number.intcomma(_dec(value), _dec(ndigits))

def intword(locale, value, format=None):
    with _locale(_dec(locale)):
        return number.intword(_dec(value), _or(format, "%.1f"))

def apnumber(locale, value):
    with _locale(_dec(locale)):
        return number.apnumber(_dec(value))

def fractional(value):
    return number.fractional(_dec(value))

def scientific(value, precision=None):
    return number.scientific(_dec(value), _or(precision, 2))

def clamp(value, format=None, floor=None, ceil=None, floor_token=None, ceil_token=None):
    return number.clamp(
        _dec(value),
        _or(format, "{:}"),
        _dec(floor),
        _dec(ceil),
        _or(floor_token, "<"),
        _or(ceil_token, ">"),
    )

def metric(value, unit=None, precision=None):
    return number.metric(_dec(value), _or(unit, ""), _or(precision, 3))

def naturaldelta(locale, value, months=None, minimum_unit=None):
    with _locale(_dec(locale)):
        return time.naturaldelta(_dec(value), _or(months, True), _or(minimum_unit, "seconds"))

def naturaltime(
    locale,
    now,
    value,
    future=None,
    months=None,
    minimum_unit=None,
    when=None,
    local_offset=None,
):
    with _locale(_dec(locale)), _clock(now, local_offset):
        return time.naturaltime(
            _dec(value),
            _or(future, False),
            _or(months, True),
            _or(minimum_unit, "seconds"),
            _dec(when),
        )

def naturalday(locale, now, value, format=None, local_offset=None):
    with _locale(_dec(locale)), _clock(now, local_offset):
        return time.naturalday(_dec(value), _or(format, "%b %d"))

def naturaldate(locale, now, value, local_offset=None):
    with _locale(_dec(locale)), _clock(now, local_offset):
        return time.naturaldate(_dec(value))

def precisedelta(locale, now, value, minimum_unit=None, suppress=None, format=None):
    with _locale(_dec(locale)), _clock(now):
        return time.precisedelta(
            _dec(value), _or(minimum_unit, "seconds"), _or(suppress, ()), _or(format, "%0.2f")
        )

__all__ = [
    "activate",
    "apnumber",
    "clamp",
    "decimal_separator",
    "fractional",
    "intcomma",
    "intword",
    "metric",
    "natural_list",
    "naturaldate",
    "naturalday",
    "naturaldelta",
    "naturalsize",
    "naturaltime",
    "ordinal",
    "precisedelta",
    "scientific",
    "thousands_separator",
]
