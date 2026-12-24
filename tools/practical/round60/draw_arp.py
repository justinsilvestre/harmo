"""Draws places where the arpeggiated-bass equivalence turns a reading offered into written differently.

usage: python3 tools/practical/round60/draw_arp.py PLACES.jsonl FRAMES.tsv SAMPLE.json COUNT

PLACES.jsonl is `harmo compare-runs BEFORE.json --json --limit 100000`, where BEFORE is a run with
`--without-equivalence arpeggio` and the run after it has the equivalence; FRAMES.tsv is the frame table of the
run after it (`bench --frames`). Places are drawn weighted by their frames, one per piece, with seed 61 (or the fifth argument); the
label to judge is the reading offered that became written differently.
"""

import bisect
import csv
import json
import pathlib
import random
import sys
from collections import defaultdict

places = [
    p
    for p in (
        json.loads(line)
        for line in pathlib.Path(sys.argv[1]).read_text().splitlines()
        if line.startswith("{")
    )
    if "before" in p
]
rows = defaultdict(list)
for r in csv.DictReader(pathlib.Path(sys.argv[2]).read_text().splitlines(), delimiter="\t"):
    rows[r["piece"]].append(r)
for piece in rows.values():
    piece.sort(key=lambda r: int(r["first_frame"]))


def changed(place):
    before = dict(x.rsplit(" ", 1) for x in place["before"])
    out = []
    for x in place["after"]:
        label, letters = x.rsplit(" ", 1)
        if letters[0] == "w" and before.get(label, "u")[0] in "du":
            out.append(label)
    return out


pool = [(p, changed(p)) for p in places if changed(p)]
print(len(pool), "places,", sum(p["frames"] for p, _ in pool), "frames")
rng = random.Random(int(sys.argv[5]) if len(sys.argv) > 5 else 61)
seen, out = set(), []
while len(out) < int(sys.argv[4]):
    place, labels = rng.choices(pool, [p["frames"] for p, _ in pool])[0]
    if place["piece"] in seen:
        continue
    seen.add(place["piece"])
    frame = place["first_frame"] + rng.randrange(place["frames"])
    piece_rows = rows[place["piece"]]
    i = bisect.bisect_right([int(r["first_frame"]) for r in piece_rows], frame) - 1
    row = piece_rows[i]
    out.append(
        {
            "piece": place["piece"],
            "time": frame * 0.125,
            "measure": row["place"].split(".")[0],
            "experts": [x for x in (row["main"], row["second"]) if x],
            "engine": labels[0],
            "before": place["before"],
            "after": place["after"],
        }
    )
for i, p in enumerate(out):
    p["name"] = f"R{i + 1:03d}"
pathlib.Path(sys.argv[3]).write_text(json.dumps(out, indent=1))
for p in out:
    print(p["name"], p["piece"][-34:], p["time"], p["experts"], "->", p["engine"])
