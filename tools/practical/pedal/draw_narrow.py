"""Draws one frame from each place that the narrowed reverse pedal credit turns written differently, leaving out
the places already judged in the first sample.

usage: python3 tools/practical/pedal/draw_narrow.py DIR

DIR holds sample.json (the first draw, made by `round60/draw_arp.py` with seed 63), cmp5.jsonl
(`harmo compare-runs BASE.json --json --limit 100000` against the run with the narrowed credit, PEDAL_BOTH=5)
and m5.tsv (that run's `bench --frames`). It writes DIR/narrow.json, drawn with seed 64.
"""

import bisect
import csv
import json
import pathlib
import random
import sys
from collections import defaultdict

d = sys.argv[1]
s = json.loads(pathlib.Path(f"{d}/sample.json").read_text())
judged = {(p["piece"], p["time"] / 0.125) for p in s}
places = [
    json.loads(line)
    for line in pathlib.Path(f"{d}/cmp5.jsonl").read_text().splitlines()
    if line.startswith("{") and "before" in line
]
rows = defaultdict(list)
for r in csv.DictReader(pathlib.Path(f"{d}/m5.tsv").read_text().splitlines(), delimiter="\t"):
    rows[r["piece"]].append(r)
for v in rows.values():
    v.sort(key=lambda r: int(r["first_frame"]))
rng = random.Random(64)
out = []
for p in places:
    if any(pc == p["piece"] and p["first_frame"] <= f < p["first_frame"] + p["frames"] for pc, f in judged):
        continue
    before = dict(x.rsplit(" ", 1) for x in p["before"])
    lab = next(
        x.rsplit(" ", 1)[0]
        for x in p["after"]
        if x.rsplit(" ", 1)[1][0] == "w" and before.get(x.rsplit(" ", 1)[0], "u")[0] in "du"
    )
    f = p["first_frame"] + rng.randrange(p["frames"])
    pr = rows[p["piece"]]
    r = pr[bisect.bisect_right([int(x["first_frame"]) for x in pr], f) - 1]
    out.append(
        {
            "piece": p["piece"],
            "time": f * 0.125,
            "measure": r["place"].split(".")[0],
            "experts": [x for x in (r["main"], r["second"]) if x],
            "engine": lab,
            "before": p["before"],
            "after": p["after"],
        }
    )
for i, p in enumerate(out):
    p["name"] = f"N{i + 1:03d}"
pathlib.Path(f"{d}/narrow.json").write_text(json.dumps(out, indent=1))
for p in out:
    print(p["name"], p["piece"][-30:], p["time"], p["experts"], p["engine"])
