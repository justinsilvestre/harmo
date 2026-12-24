"""Draws the places judged for round 59's rejected trial: readings that the trial offers and the base does not.

usage: python3 tools/practical/r59/draw.py COMPARE.jsonl OUT.json [SEED]

COMPARE.jsonl is `harmo compare-runs BASE TRIAL --json` on `tune`. A reading is recovered where the trial's
list holds it and the base's does not. The draw takes, from each collection of `tune` with ten or more pieces,
6 places where a recovered reading is unexplained and 2 where one is written differently or defensible (the
control), at most one place per piece in each group, and one recovered reading per place.
"""

import json
import pathlib
import random
import sys

UNEXPLAINED, CONTROL = 6, 2
SMALL = {"tune-keyboard_other", "tune-variations_and_grounds"}


def main():
    rows = [
        json.loads(line)
        for line in pathlib.Path(sys.argv[1]).read_text().splitlines()
        if line.startswith('{"after"')
    ]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 59
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in manifest}
    pools = {}
    for row in rows:
        before = {r.rsplit(" ", 1)[0] for r in row["before"]}
        for rank, reading in enumerate(row["after"]):
            label, letters = reading.rsplit(" ", 1)
            if label in before:
                continue
            group = "unexplained" if letters[0] == "u" else "control" if letters[0] in "wd" else None
            if group:
                key = (collection[row["piece"]], group)
                pools.setdefault(key, []).append((row, label, letters, rank))
    rng = random.Random(seed)
    sample = []
    for (coll, group), pool in sorted(pools.items()):
        if coll in SMALL or coll is None:
            continue
        pool.sort(key=lambda x: (x[0]["piece"], x[0]["first_frame"], x[3]))
        rng.shuffle(pool)
        seen, want = set(), UNEXPLAINED if group == "unexplained" else CONTROL
        for row, label, letters, rank in pool:
            if row["piece"] in seen:
                continue
            seen.add(row["piece"])
            sample.append(
                {
                    "piece": row["piece"],
                    "time": row["first_frame"] / 8,
                    "place": row["place"],
                    "reading": label,
                    "letters": letters,
                    "rank": rank,
                    "group": group,
                    "collection": coll,
                    "before": row["before"],
                    "after": row["after"],
                    "kinds": row["kinds"],
                    "frames": row["frames"],
                }
            )
            if len(seen) == want:
                break
    rng.shuffle(sample)
    for index, place in enumerate(sample, 1):
        place["name"] = f"R{index:03d}"
    pathlib.Path(sys.argv[2]).write_text(json.dumps(sample, indent=1, ensure_ascii=False))
    print(len(sample), "places;", sum(p["group"] == "unexplained" for p in sample), "unexplained")


main()
