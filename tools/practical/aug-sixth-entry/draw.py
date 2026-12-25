"""Draws a blind sample of the readings that letting an augmented sixth chord bring in its key adds and drops, with
the readings kept beside the added ones.

usage (from the repository root):
  ./target/release/harmo compare-runs BEFORE.json AFTER.json --json > compare.jsonl
  python3 tools/practical/aug-sixth-entry/draw.py compare.jsonl DIR SEED COUNT_ADDED MIN_DOUBTFUL COUNT_DROPPED COUNT_KEPT

It writes DIR/sample.json (every place, with its side), the places named U001 on, shuffled. Of the added
readings, MIN_DOUBTFUL are drawn from the doubtful ones (against a tendency, or unexplained) and the rest from all
the others not yet drawn. A kept reading is one that both runs offer, at a moment where a reading is added, and
that neither ranks first. Each side is drawn from as many pieces as it can, and no two places of a side lie within
the stretch a judge reads (8 quarter notes before the moment to 24 after) of one another. A judge reads places.json
and text/, which are made from sample.json by
  python3 tools/practical/aug-sixth-entry/texts.py DIR/sample.json WORK_DIR DIR/text DIR/places.json
"""

import json
import pathlib
import random
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent.parent / "listener"))
from draw import VERDICTS, rows_of, summary

DOUBTFUL = ("tendency", "unexplained")
REACH = 32.0


def kept_of(path):
    """Returns the readings that both runs offer, not first in either, at the moments where one is added."""
    kept, seen = [], set()
    for line in pathlib.Path(path).read_text().splitlines():
        row = json.loads(line)
        if "piece" not in row or (row["piece"], row["first_frame"]) in seen:
            continue
        seen.add((row["piece"], row["first_frame"]))
        names = {r.rsplit(" ", 1)[0] for r in row["before"]}
        if not {r.rsplit(" ", 1)[0] for r in row["after"]} - names:
            continue
        for reading in set(row["after"][1:]) & set(row["before"][1:]):
            label, letters = reading.rsplit(" ", 1)
            place = {k: row[k] for k in ("piece", "place", "first_frame", "frames")}
            judged = {"judged": label, "verdict": VERDICTS[letters[0]], "layer": "chord"}
            first = row["after"][0].rsplit(" ", 1)[0]
            kept.append({**place, "time": row["first_frame"] / 8, "first": first, **judged})
    return sorted(kept, key=lambda r: (r["piece"], r["first_frame"], r["judged"]))


def spread(rows, collection, rng, count):
    """Draws `count` places, first one to a piece, collections taking turns, then further ones of pieces drawn,
    none within REACH quarter notes of another, weighted by frames."""
    rows = [r for r in rows if collection.get(r["piece"])]
    chosen = []

    def free(row, pieces_only):
        mine = [c for c in chosen if c["piece"] == row["piece"]]
        return not mine if pieces_only else all(abs(c["time"] - row["time"]) >= REACH for c in mine)

    pools = {}
    for row in rows:
        pools.setdefault(collection[row["piece"]], []).append(row)
    order = sorted(pools)
    rng.shuffle(order)
    for pieces_only in (True, False):
        progress = True
        while progress and len(chosen) < count:
            progress = False
            for coll in order:
                pool = [r for r in pools[coll] if free(r, pieces_only)]
                if pool and len(chosen) < count:
                    row = rng.choices(pool, weights=[r["frames"] for r in pool])[0]
                    chosen.append({**row, "group": "whole", "collection": coll})
                    progress = True
    return chosen


def main():
    path, out = sys.argv[1], pathlib.Path(sys.argv[2])
    seed, count_added, min_doubtful, count_dropped, count_kept = map(int, sys.argv[3:8])
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    manifest = manifest["pieces"] if isinstance(manifest, dict) else manifest
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in manifest}
    added, dropped = rows_of(path, None)
    kept = kept_of(path)
    for name, rows in (("added", added), ("dropped", dropped), ("kept", kept)):
        summary(name, rows)
    rng = random.Random(seed)
    sample = {}
    doubtful = [r for r in added if r["verdict"] in DOUBTFUL]
    sample["added"] = spread(doubtful, collection, rng, min_doubtful)
    taken = {(r["piece"], r["first_frame"], r["judged"]) for r in sample["added"]}
    rest = [r for r in added if (r["piece"], r["first_frame"], r["judged"]) not in taken]
    others = spread(rest, collection, rng, count_added - min_doubtful)
    sample["added"] += others
    sample["dropped"] = spread(dropped, collection, rng, count_dropped)
    sample["kept"] = spread(kept, collection, rng, count_kept)
    everything = [{**row, "side": side} for side, rows in sample.items() for row in rows]
    rng.shuffle(everything)
    for index, place in enumerate(everything, 1):
        place["name"] = f"U{index:03d}"
    out.joinpath("sample.json").write_text(json.dumps(everything, indent=1, ensure_ascii=False) + "\n")
    for side, rows in sample.items():
        verdicts = {}
        for row in rows:
            verdicts[row["verdict"]] = verdicts.get(row["verdict"], 0) + 1
        print(side, len(rows), "places,", len({r["piece"] for r in rows}), "pieces, by verdict", verdicts)


main()
