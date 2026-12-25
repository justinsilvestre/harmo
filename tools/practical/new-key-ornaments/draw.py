"""Draws a blind sample of the readings that hearing ornaments as no signs of a key (docs/design/listener-state.md,
decision 64) removes and adds, with readings kept beside those removed.

As tools/practical/opening-key/draw.py, with three differences:
- each reading is marked with the part of the decision that acts: the first of the runs, each with one part more, in
  which it is removed or added;
- a third of the readings removed come from the last part, the incomplete neighbours;
- the kept readings are drawn from the places where a reading was removed.

usage (from the repository root), where each RUN holds one part more than the one before, the last holding all:
  ./target/release/harmo compare-runs BEFORE.json RUN.json --json > RUN.jsonl
  python3 tools/practical/new-key-ornaments/draw.py DIR SEED RUN1.jsonl RUN2.jsonl RUN3.jsonl RUN4.jsonl
  python3 tools/practical/opening-key/texts.py DIR/sample.json WORK_DIR DIR/text DIR/places.json
"""

import importlib.util
import json
import pathlib
import random
import sys

PATH = pathlib.Path(__file__).parent.parent / "opening-key" / "draw.py"
spec = importlib.util.spec_from_file_location("opening_key_draw", PATH)
opening_key = importlib.util.module_from_spec(spec)
spec.loader.exec_module(opening_key)

PARTS = ("alone", "beside other members", "common chord", "incomplete neighbour")
LAST = PARTS[-1]
# How many readings to draw: of the side, from the last part or the others, acceptable or not, and how many.
QUOTAS = [
    ("removed", True, True, 3),
    ("removed", True, False, 5),
    ("removed", False, True, 5),
    ("removed", False, False, 11),
    ("added", None, True, 6),
    ("added", None, False, 6),
    ("kept", None, True, 8),
    ("kept", None, False, 8),
]
COUNTS = {"removed": 24, "added": 12, "kept": 16}


def changes_of(path):
    """Returns the readings added and removed at each piece and frame of a comparison."""
    changes = {}
    for line in pathlib.Path(path).read_text().splitlines():
        row = json.loads(line)
        if "piece" not in row:
            continue
        before, after = ({r.rsplit(" ", 1)[0] for r in row[side]} for side in ("before", "after"))
        for frame in range(row["first_frame"], row["first_frame"] + row["frames"]):
            changes[row["piece"], frame] = {"added": after - before, "removed": before - after}
    return changes


def marked(rows, side, by_part):
    """Returns the rows of a side, each with the first part in which its reading changes so."""

    def part_of(row):
        at = (row["piece"], row["first_frame"])
        changed = (row["judged"] in changes.get(at, {}).get(side, ()) for changes in by_part)
        return next(part for part, is_changed in zip(PARTS, changed) if is_changed)

    return [{**row, "side": side, "part": part_of(row)} for row in rows]


def main():
    out, seed, paths = pathlib.Path(sys.argv[1]), int(sys.argv[2]), sys.argv[3:]
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in manifest}
    by_part = [changes_of(path) for path in paths]
    added, removed = opening_key.rows_of(paths[-1], None)
    kept = [
        {**row, "side": "kept", "part": None} for row in opening_key.kept_beside_added(paths[-1], removed)
    ]
    rows = marked(added, "added", by_part) + marked(removed, "removed", by_part) + kept
    rows = [{**row, "collection": collection[row["piece"]] or "other"} for row in rows]
    for part in PARTS:
        of_part = [row for row in rows if row["part"] == part]
        opening_key.summary(part, of_part)
    rng, used, sample = random.Random(seed), set(), []
    for side, is_last, is_acceptable, count in QUOTAS:
        pool = [
            row
            for row in rows
            if row["side"] == side
            and is_last in (None, row["part"] == LAST)
            and (row["verdict"] in opening_key.ACCEPTABLE) == is_acceptable
        ]
        sample += opening_key.draw_quota(pool, count, rng, used)
    # Where a quota finds too few pieces, others of its side stand in.
    for side, count in COUNTS.items():
        missing = count - sum(row["side"] == side for row in sample)
        pool = [row for row in rows if row["side"] == side]
        sample += opening_key.draw_quota(pool, missing, rng, used)
    rng.shuffle(sample)
    for index, place in enumerate(sample, 1):
        place["name"] = f"N{index:03d}"
    out.joinpath("sample.json").write_text(json.dumps(sample, indent=1, ensure_ascii=False) + "\n")
    print(len(sample), "places in", len({row["piece"] for row in sample}), "pieces")


if __name__ == "__main__":
    main()
