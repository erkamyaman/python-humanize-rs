"""Best of the runs in <folder>/<side>-<n>.json, as Markdown tables. Usage: summary.py <folder>"""

import json
import math
import sys
from pathlib import Path

OUT = Path(sys.argv[1])
ORDER = [
    "naturalsize", "intcomma", "intword", "ordinal", "naturaldelta", "naturaltime",
    "precisedelta", "natural_list", "fractional", "metric",
]
runs = {
    side: [json.loads(p.read_text()) for p in sorted(OUT.glob(f"{side}-[0-9].json"))]
    for side in ("python", "rust")
}


def best(side, which, name):
    return min(r["ns_per_call"][which][name] for r in runs[side])


titles = {"all": "All selected inputs", "defaults": "Only calls with default options"}
for which, title in titles.items():
    print(f"## {title}\n\nNanoseconds per call, best of {len(runs['python'])} runs.\n")
    print("| Function | Inputs | humanize | python-humanize-rs | Speedup |")
    print("| --- | ---: | ---: | ---: | ---: |")
    ratios = []
    for name in ORDER:
        py, rs = (best(s, which, name) for s in ("python", "rust"))
        ratios.append(py / rs)
        n = runs["python"][0]["inputs"][which][name]
        assert all(r["inputs"][which][name] == n for side in runs.values() for r in side)
        print(f"| `{name}` | {n:,} | {py:.0f} | {rs:.0f} | {py / rs:.2f}x |")
    mean = math.exp(sum(map(math.log, ratios)) / len(ratios))
    print(f"\nGeometric mean: {mean:.2f}x (above 1 is faster than Python).\n")
print("An empty Python call with its loop costs "
      f"{min(r['empty_call_ns'] for r in runs['python']):.0f} ns, included in the Python numbers.")
