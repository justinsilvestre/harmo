"""Draws a blind sample of the readings that the conditions on a key to come (docs/design/listener-state.md, decision 6) add
and drop, with those kept beside them: at a moment where a reading is dropped, one that both runs offer, other than the first.

As tools/practical/listener/draw.py otherwise, which draws the readings added and dropped.

usage (from the repository root):
  ./target/release/harmo compare-runs BEFORE.json AFTER.json --json > compare.jsonl
  python3 tools/practical/key-to-come/draw.py compare.jsonl OUT.json SEED COUNT_PER_SIDE
"""

import json
import pathlib
import random
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent.parent / "listener"))
from draw import VERDICTS, draw_more, rows_of, summary


def kept_of(path):
    kept = []
    for line in pathlib.Path(path).read_text().splitlines():
        row = json.loads(line)
        if "piece" not in row or not set(row["before"]) - set(row["after"]):
            continue
        for reading in set(row["after"][1:]) & set(row["before"][1:]):
            label, letters = reading.rsplit(" ", 1)
            place = {k: row[k] for k in ("piece", "place", "first_frame", "frames")}
            judged = {"judged": label, "verdict": VERDICTS[letters[0]], "layer": "chord"}
            first = row["after"][0].rsplit(" ", 1)[0]
            kept.append({**place, "time": row["first_frame"] / 8, "first": first, **judged})
    return sorted(kept, key=lambda r: (r["piece"], r["first_frame"], r["judged"]))


def main():
    path, out, seed, count = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in manifest}
    added, dropped = rows_of(path, None)
    sides = {"added": added, "dropped": dropped, "kept": kept_of(path)}
    rng = random.Random(seed)
    sample = []
    for side, rows in sides.items():
        summary(side, rows)
        sample += [{**row, "side": side} for row in draw_more(rows, collection, rng, count)]
    rng.shuffle(sample)
    for index, place in enumerate(sample, 1):
        place["name"] = f"K{index:03d}"
    pathlib.Path(out).write_text(json.dumps(sample, indent=1, ensure_ascii=False) + "\n")
    print(len(sample), "places")


main()
