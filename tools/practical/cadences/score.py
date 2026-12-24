"""Tallies the two judges' verdicts on the cadence sample by group."""

import collections
import json
import pathlib

S = pathlib.Path(__file__).parent
places = {p["name"]: p for p in json.loads(pathlib.Path(f"{S}/places.json").read_text())}
judges = [
    {v["name"]: v for v in json.loads(pathlib.Path(f"{S}/verdicts-{n}.json").read_text())} for n in (1, 2)
]
for group in ("R", "A"):
    counts = collections.Counter()
    agree = 0
    names = [n for n, p in places.items() if p["group"] == group]
    for name in names:
        verdicts = [j[name]["verdict"] for j in judges]
        counts.update(verdicts)
        agree += verdicts[0] == verdicts[1]
    print(group, len(names), "places", dict(counts), "agree", agree)
    for name in names:
        p = places[name]
        print(
            " ",
            name,
            p["piece"][-24:],
            p["measure"],
            p["expert"],
            "|",
            p["judge"],
            "->",
            [j[name]["verdict"] for j in judges],
        )
