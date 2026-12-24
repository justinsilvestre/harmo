"""Draws the sample of moments whose notes state no chord, with a control, from a frame table.

usage: python3 tools/practical/round60/draw_thin.py FRAMES.tsv SAMPLE.json

FRAMES.tsv is written by `harmo bench --set tune --frames FRAMES.tsv`. Places are drawn weighted by their
frames, at most one per piece in each stratum, with seed 60: 12 moments whose notes state no chord where no
reading offered is acceptable, 8 such moments where one is, and 8 moments with nothing acceptable whose notes
do state a chord.
"""

import csv
import json
import pathlib
import random
import sys

rows = list(csv.DictReader(pathlib.Path(sys.argv[1]).read_text().splitlines(), delimiter="\t"))
rng = random.Random(60)


def draw(pred, n, tag):
    pool = [r for r in rows if pred(r)]
    weights = [int(r["frames"]) for r in pool]
    seen, out = set(), []
    while len(out) < n:
        r = rng.choices(pool, weights)[0]
        if r["piece"] in seen:
            continue
        seen.add(r["piece"])
        frame = int(r["first_frame"]) + rng.randrange(int(r["frames"]))
        out.append(
            {
                "piece": r["piece"],
                "time": frame * 0.125,
                "measure": r["place"].split(".")[0],
                "experts": [x for x in (r["main"], r["second"]) if x],
                "engine": "",
                "stratum": tag,
                "offered": r["offered"],
                "best": r["best"],
            }
        )
    return out


def none(r):
    return r["best"] in "u-"


places = (
    draw(lambda r: r["thin"] == "thin" and none(r), 12, "thin, nothing acceptable")
    + draw(lambda r: r["thin"] == "thin" and not none(r), 8, "thin, acceptable")
    + draw(lambda r: r["thin"] != "thin" and none(r), 8, "control: not thin, nothing acceptable")
)
rng.shuffle(places)
for i, p in enumerate(places):
    p["name"] = f"T{i + 1:03d}"
pathlib.Path(sys.argv[2]).write_text(json.dumps(places, indent=1))
for p in places:
    print(p["name"], p["stratum"][:14], p["piece"][-34:], p["time"], p["experts"], "|", p["offered"][:60])
