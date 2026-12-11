"""Counts the two judges' verdicts of a sample drawn by draw.py, by side and by the bench's verdict.

usage: python3 tools/practical/entry/score.py SAMPLE_DIR
"""

import collections
import json
import pathlib
import sys

d = pathlib.Path(sys.argv[1])
sample = {x["name"]: x for x in json.loads((d / "sample.json").read_text())}
judges = [{x["name"]: x for x in json.loads((d / f"verdicts/{j}.json").read_text())} for j in "AB"]
for side in sorted({x["side"] for x in sample.values()}):
    chords, keys = collections.Counter(), collections.Counter()
    by_bench = collections.defaultdict(collections.Counter)
    for name, place in sample.items():
        if place["side"] != side:
            continue
        for judge in judges:
            chords[judge[name]["verdict"]] += 1
            keys[judge[name]["key_verdict"]] += 1
            by_bench[place["verdict"]][judge[name]["verdict"]] += 1
    print(side, "chord", dict(chords), "key", dict(keys))
    for verdict, counts in sorted(by_bench.items()):
        print("   bench", verdict, dict(counts))
agree = sum(judges[0][n]["verdict"] == judges[1][n]["verdict"] for n in sample)
print("judges agree on the chord at", agree, "of", len(sample))
