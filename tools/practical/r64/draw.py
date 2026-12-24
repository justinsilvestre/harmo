"""Draws the places judged for the rules that round 64 keeps in a changed form, which add keys offered by layer.

usage: python3 tools/practical/r64/draw.py ADDED.jsonl OUT.json [SEED]

ADDED.jsonl is `harmo probe-added-keys --set tune`: each run of frames where a key offered by layer two bars on
was added by one of the rules (parallel, tonicized, pivot_alone, pivot_beside), with the bench's verdict on the key alone. For each
rule the draw takes 20 places, going round the collections of `tune` with ten or more pieces in a shuffled order and
taking one place from each in turn, with each run weighted by its frames so that the sample stands for the moments
the bench counts; the moment is a frame drawn within the run. A piece gives at most one place in the whole sample.
"""

import json
import pathlib
import random
import sys

PER_RULE = 20
RULES = ("parallel", "pivot_alone", "pivot_beside")
SMALL = {"tune-keyboard_other", "tune-variations_and_grounds"}


def main():
    rows = [json.loads(line) for line in pathlib.Path(sys.argv[1]).read_text().splitlines()]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 64
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in manifest}
    rng = random.Random(seed)
    used, sample = set(), []
    for rule in RULES:
        pools = {}
        for row in rows:
            coll = collection[row["piece"]]
            if row["rule"] == rule and coll and coll not in SMALL:
                pools.setdefault(coll, []).append(row)
        order = sorted(pools)
        rng.shuffle(order)
        taken = 0
        while taken < PER_RULE:
            progress = False
            for coll in order:
                pool = [row for row in pools[coll] if row["piece"] not in used]
                if not pool or taken == PER_RULE:
                    continue
                row = rng.choices(pool, weights=[r["frames"] for r in pool])[0]
                frame = row["first_frame"] + rng.randrange(row["frames"])
                used.add(row["piece"])
                sample.append({**row, "frame": frame, "time": frame / 8, "collection": coll})
                taken += 1
                progress = True
            if not progress:
                break
    rng.shuffle(sample)
    for index, place in enumerate(sample, 1):
        place["name"] = f"K{index:03d}"
    pathlib.Path(sys.argv[2]).write_text(json.dumps(sample, indent=1, ensure_ascii=False))
    print(len(sample), "places")


main()
