"""Picks the inputs both benchmarks run, from the recorded cases of python-humanize-rs.

Kept: English calls (locale null) that returned a value, whose arguments the typed Rust API can
take (int, float, timedelta, datetime, lists of str or of int, options of their own type).
Left out: strings read as numbers, None, bool, Decimal, Fraction, other languages, exceptions,
other time zones, answers longer than 1,000 characters.

Usage: select_cases.py <cases.jsonl.gz> <inputs.jsonl>
"""

import collections
import gzip
import json
import sys

PARAMS = {
    "naturalsize": ["locale", "value", "binary", "gnu", "format"],
    "intcomma": ["locale", "value", "ndigits"],
    "intword": ["locale", "value", "format"],
    "ordinal": ["locale", "value", "gender"],
    "naturaldelta": ["locale", "value", "months", "minimum_unit"],
    "naturaltime": ["locale", "now", "value", "future", "months", "minimum_unit", "when"],
    "precisedelta": ["locale", "now", "value", "minimum_unit", "suppress", "format"],
    "natural_list": ["items"],
    "fractional": ["value"],
    "metric": ["value", "unit", "precision"],
}
OPTION_TYPES = {
    "binary": bool, "gnu": bool, "format": str, "ndigits": int, "gender": str, "months": bool,
    "future": bool, "minimum_unit": str, "unit": str, "precision": int,
}
SPECIAL = {"NaN", "Infinity", "-Infinity"}
LONGEST = 1000


def is_int(v):
    return isinstance(v, int) and not isinstance(v, bool)


def value_of(fn, v):
    """The value as [kind, payload], or None when the typed API does not take it."""
    if is_int(v):
        return ["int", str(v)]
    if isinstance(v, float):
        return ["float", repr(v)]
    if isinstance(v, dict) and len(v) == 1:
        ((key, inner),) = v.items()
        if key == "$int":
            return ["int", inner]
        if key == "$float":
            return ["float", inner]
        if key == "$num" and inner not in SPECIAL:
            return ["float", "-0.0"]
        if key == "$timedelta" and fn in ("naturaldelta", "naturaltime", "precisedelta"):
            return ["timedelta", inner]
        if key == "$datetime" and fn == "naturaltime":
            return ["datetime", inner]
    if fn == "natural_list" and isinstance(v, list) and v:
        if all(isinstance(x, str) for x in v):
            return ["strs", v]
        if all(is_int(x) for x in v):
            return ["ints", v]
    return None


def options_of(fn, bound):
    """The options that were given, or None when one has a type the typed API does not take."""
    out = {}
    for name in PARAMS[fn]:
        v = bound.get(name)
        if name in ("locale", "value", "items") or v is None:
            continue
        if name in ("now", "when"):
            if not (isinstance(v, dict) and list(v) == ["$datetime"]):
                return None
            out[name] = v["$datetime"]
        elif name == "suppress":
            if isinstance(v, dict) and list(v) == ["$tuple"]:
                v = v["$tuple"]
            if not (isinstance(v, list) and all(isinstance(s, str) for s in v)):
                return None
            out[name] = v
        else:
            want = OPTION_TYPES[name]
            if type(v) is not want or (want is int and v < 0):
                return None
            out[name] = v
    return out


def main(src, dest):
    total, kept, seen = collections.Counter(), collections.Counter(), set()
    rows = []
    with gzip.open(src, "rt", encoding="utf-8") as cases:
        for line in cases:
            case = json.loads(line)
            fn = case["fn"]
            if fn not in PARAMS:
                continue
            total[fn] += 1
            bound = dict(zip(PARAMS[fn], case["args"])) | case.get("kwargs", {})
            if bound.get("locale") is not None or not isinstance(case.get("ok"), str):
                continue
            if len(case["args"]) > len(PARAMS[fn]) or len(case["ok"]) > LONGEST:
                continue
            value = value_of(fn, bound.get("items" if fn == "natural_list" else "value"))
            options = options_of(fn, bound)
            if value is None or options is None:
                continue
            if fn == "naturaltime":
                # The recorded clock, given as humanize's own `when` parameter.
                options["when"] = options.pop("when", None) or options["now"]
            options.pop("now", None)
            row = {"fn": fn, "value": value, "options": options, "expect": case["ok"]}
            text = json.dumps(row, ensure_ascii=False)
            if text in seen:
                continue
            seen.add(text)
            kept[fn] += 1
            rows.append((list(PARAMS).index(fn), list(options), text))
    # Calls that give the same options stay together, so both sides run them in the same order.
    rows.sort(key=lambda r: r[:2])
    with open(dest, "w", encoding="utf-8") as out:
        out.writelines(text + "\n" for *_, text in rows)
    for fn in PARAMS:
        print(f"{fn:14} {kept[fn]:5} of {total[fn]:5} recorded calls")


if __name__ == "__main__":
    main(*sys.argv[1:])
