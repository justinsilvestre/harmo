"""Draws a blind sample of the readings that hearing a neighbouring tone as no sign of a key (docs/design/listener-state.md,
decision 64) removes and adds, with readings kept beside those removed.

As tools/practical/opening-key/draw.py, except that each side is drawn from the whole set, with no half set aside for the
songs and textbooks, and that the kept readings are drawn from the places where a reading was removed.

usage (from the repository root):
  ./target/release/harmo compare-runs BEFORE.json AFTER.json --json > compare.jsonl
  python3 tools/practical/new-key-ornaments/draw.py compare.jsonl DIR SEED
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

# How many readings to draw of each side: the acceptable ones, and the others.
QUOTAS = {"removed": (8, 16), "added": (6, 6), "kept": (8, 8)}


def draw_side(rows, quotas, rng, used):
    """Draws the acceptable readings and the others; where one kind has too few, the other stands in."""
    of_kind = [
        [row for row in rows if (row["verdict"] in opening_key.ACCEPTABLE) == kind] for kind in (True, False)
    ]
    drawn = [opening_key.draw_quota(pool, count, rng, used) for pool, count in zip(of_kind, quotas)]
    sample = drawn[0] + drawn[1]
    return sample + opening_key.draw_quota(rows, sum(quotas) - len(sample), rng, used)


def main():
    path, out, seed = sys.argv[1], pathlib.Path(sys.argv[2]), int(sys.argv[3])
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), "other") for p in manifest}
    added, removed = opening_key.rows_of(path, None)
    sides = {"removed": removed, "added": added, "kept": opening_key.kept_beside_added(path, removed)}
    rng, used, sample = random.Random(seed), set(), []
    for side, rows in sides.items():
        opening_key.summary(side, rows)
        rows = [{**row, "collection": collection[row["piece"]]} for row in rows]
        sample += [{**row, "side": side} for row in draw_side(rows, QUOTAS[side], rng, used)]
    rng.shuffle(sample)
    for index, place in enumerate(sample, 1):
        place["name"] = f"N{index:03d}"
    out.joinpath("sample.json").write_text(json.dumps(sample, indent=1, ensure_ascii=False) + "\n")
    print(len(sample), "places in", len({row["piece"] for row in sample}), "pieces")


if __name__ == "__main__":
    main()
