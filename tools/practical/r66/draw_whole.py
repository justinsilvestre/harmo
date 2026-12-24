"""Draws the places judged for round 66's second trial: the first reading offered whole, as heard over the bass at
the moment itself, added to the readings offered where the list has room.

usage: python3 tools/practical/r66/draw_whole.py COMPARE.jsonl OUT.json [SEED [COUNT]]

COMPARE holds `harmo compare-runs BEFORE AFTER --json` for bench runs without and with the trial. A reading counts as
added where AFTER offers it at a run of frames and BEFORE does not. The draw goes round the collections as draw.py
does. The moment is the run's first frame, an eighth of a quarter note each.
"""

import json
import pathlib
import random
import sys

SMALL = {"tune-keyboard_other", "tune-variations_and_grounds"}
VERDICTS = {"r": "right", "w": "written differently", "d": "defensible", "u": "unexplained"}


def main():
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 66
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 20
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in manifest}
    rows, seen = [], set()
    for line in pathlib.Path(sys.argv[1]).read_text().splitlines():
        row = json.loads(line)
        if "piece" not in row:
            continue
        if (row["piece"], row["first_frame"]) in seen:
            continue
        seen.add((row["piece"], row["first_frame"]))
        before = {r.rsplit(" ", 1)[0] for r in row["before"]}
        for reading in row["after"]:
            label, letters = reading.rsplit(" ", 1)
            if label not in before:
                rows.append(
                    {
                        "piece": row["piece"],
                        "place": row["place"],
                        "time": row["first_frame"] / 8,
                        "first_frame": row["first_frame"],
                        "frames": row["frames"],
                        "first": row["after"][0].rsplit(" ", 1)[0],
                        "judged": label,
                        "verdict": VERDICTS[letters[0]],
                        "layer": "chord",
                    }
                )
    verdicts = {}
    for r in rows:
        verdicts[r["verdict"]] = verdicts.get(r["verdict"], 0) + r["frames"]
    print(f"{len(rows)} additions over {sum(r['frames'] for r in rows)} frames, by verdict {verdicts}")
    rng = random.Random(seed)
    pools = {}
    for row in rows:
        coll = collection.get(row["piece"])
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
            sample.append({**row, "group": "whole", "collection": coll})
            progress = True
        if not progress:
            break
    rng.shuffle(sample)
    for index, place in enumerate(sample, 1):
        place["name"] = f"C{index:03d}"
    pathlib.Path(sys.argv[2]).write_text(json.dumps(sample, indent=1, ensure_ascii=False))
    print(len(sample), "places")


if __name__ == "__main__":
    main()
