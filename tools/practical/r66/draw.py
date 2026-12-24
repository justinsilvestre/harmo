"""Draws the places judged for round 66's trial: the leading chord as heard at the moment itself, over the chord
member sounding lowest then, with its seventh only if it sounds then, added to the chords offered by layer.

usage: python3 tools/practical/r66/draw.py BASE.jsonl TRIAL.jsonl OUT.json [SEED [COUNT]]

BASE and TRIAL hold `harmo probe-layer-offers --set tune` from builds of the engine without and with the trial. A
chord counts as added where the trial's build offers it at a slice and the base's does not. The draw takes COUNT
places (20 by default) as round 65's did: going round the collections of `tune` with ten or more pieces in a shuffled
order, one place from each in turn, each slice weighted by its labelled frames, and a piece gives at most one place
in the whole sample. The moment is the slice's start.
"""

import json
import pathlib
import random
import sys

SMALL = {"tune-keyboard_other", "tune-variations_and_grounds"}


def load(path):
    return {(row["piece"], row["time"]): row for row in map(json.loads, open(path))}


def added(base, trial):
    """Returns each chord that the trial offers at a slice where the base does not, with its row."""
    rows = []
    for at, row in trial.items():
        before = {o["name"] for o in base.get(at, {}).get("chords", [])}
        for offer in row["chords"]:
            if offer["name"] not in before:
                rows.append(
                    {
                        **{k: v for k, v in row.items() if k not in ("keys", "chords")},
                        "judged": offer["name"],
                        "verdict": offer["verdict"],
                        "layer": "chord",
                    }
                )
    return rows


def main():
    seed = int(sys.argv[4]) if len(sys.argv) > 4 else 66
    count = int(sys.argv[5]) if len(sys.argv) > 5 else 20
    rows = added(load(sys.argv[1]), load(sys.argv[2]))
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in manifest}
    verdicts = {}
    for r in rows:
        verdicts[r["verdict"]] = verdicts.get(r["verdict"], 0) + r["frames"]
    print(
        f"{len(rows)} additions over {sum(r['frames'] for r in rows)} labelled frames, by verdict {verdicts}"
    )
    rng = random.Random(seed)
    pools = {}
    for row in rows:
        coll = collection[row["piece"]]
        if coll and coll not in SMALL:
            pools.setdefault(coll, []).append(row)
    order = sorted(pools)
    rng.shuffle(order)
    used, sample = set(), []
    while len(sample) < count:
        progress = False
        for coll in order:
            pool = [row for row in pools[coll] if row["piece"] not in used]
            if not pool or len(sample) == count:
                continue
            row = rng.choices(pool, weights=[r["frames"] for r in pool])[0]
            used.add(row["piece"])
            sample.append({**row, "group": "lowest", "collection": coll})
            progress = True
        if not progress:
            break
    rng.shuffle(sample)
    for index, place in enumerate(sample, 1):
        place["name"] = f"C{index:03d}"
    pathlib.Path(sys.argv[3]).write_text(json.dumps(sample, indent=1, ensure_ascii=False))
    print(len(sample), "places")


main()
