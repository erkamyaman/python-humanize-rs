"""Times humanize from Python on the selected inputs, called as a Python program calls it.

Usage: TZ=UTC python3 bench.py <inputs.jsonl> <out.json>

Every answer is compared with the recorded one before anything is timed.
"""

import datetime as dt
import gc
import json
import os
import platform
import sys
import time
from pathlib import Path

WARM_UP, ROUND, ROUNDS = 0.2, 0.02, 25


def load(src):
    rows = {}
    for line in open(src, encoding="utf-8"):
        r = json.loads(line)
        kind, v = r["value"]
        if kind == "int":
            v = int(v)
        elif kind == "float":
            v = float(v)
        elif kind == "timedelta":
            v = dt.timedelta(days=v[0], seconds=v[1], microseconds=v[2])
        elif kind == "datetime":
            v = dt.datetime.fromisoformat(v)
        o = r["options"]
        if "when" in o:
            o["when"] = dt.datetime.fromisoformat(o["when"])
        rows.setdefault(r["fn"], []).append((v, o, r["expect"]))
    return rows


def functions():
    import humanize

    names = [
        "naturalsize", "intcomma", "intword", "ordinal", "naturaldelta", "naturaltime",
        "precisedelta", "natural_list", "fractional", "metric",
    ]
    return {n: getattr(humanize, n) for n in names}


def build(f, rows):
    """A pass over the rows as plain calls, one loop per set of options: `f(v, binary=a)`."""
    groups = {}
    for v, o, _ in rows:
        groups.setdefault(tuple(o), []).append((v, *o.values()))
    code = ["def run():"]
    for i, names in enumerate(groups):
        args = "".join(f", {n}=o{k}" for k, n in enumerate(names))
        target = "".join(f", o{k}" for k in range(len(names)))
        code += [f"    for v{target or ','} in g{i}:", f"        f(v{args})"]
    scope = {"f": f} | {f"g{i}": g for i, g in enumerate(groups.values())}
    # The groups and the function as locals, like any function-level code.
    code[0] = "def run(" + ", ".join(f"{k}={k}" for k in scope) + "):"
    exec("\n".join(code), scope)
    return scope["run"]


def measure(run, calls):
    """Nanoseconds per call: 0.2 s of warm-up, then the fastest of 25 rounds of about 20 ms."""
    clock = time.perf_counter
    passes, start = 0, clock()
    while clock() - start < WARM_UP:
        run()
        passes += 1
    n = max(1, round(ROUND / ((clock() - start) / passes)))
    best = float("inf")
    for _ in range(ROUNDS):
        start = clock()
        for _ in range(n):
            run()
        best = min(best, clock() - start)
    return best / (n * calls) * 1e9


def main(src, dest):
    fns = functions()
    out = {
        "side": "python", "python": platform.python_version(), "load": os.getloadavg()[0],
        "ns_per_call": {}, "inputs": {},
    }
    rows = load(src)
    for name, f in fns.items():
        for v, o, want in rows[name]:
            got = f(v, **o)
            if got != want:
                sys.exit(f"{name}({v!r}, {o}): got {got!r}, recorded {want!r}")
    gc.disable()
    for which in ("all", "defaults"):
        out["ns_per_call"][which], out["inputs"][which] = {}, {}
        for name, f in fns.items():
            picked = [r for r in rows[name] if which == "all" or not (r[1].keys() - {"when"})]
            out["inputs"][which][name] = len(picked)
            out["ns_per_call"][which][name] = round(measure(build(f, picked), len(picked)), 2)
    # What the loop and an empty call cost, for scale.
    empty = build(lambda v: None, [(1, {}, None)] * 1000)
    out["empty_call_ns"] = round(measure(empty, 1000), 2)
    Path(dest).write_text(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
