"""Draws a blind sample of what a change to the search adds and removes from the readings offered, in the
format of tools/practical/r68/narrowed/sample.json, with `side` "added acceptable", "added poor" or "dropped".

usage (from the repository root):
  ./target/release/harmo compare-runs BEFORE.json AFTER.json --json > compare.jsonl
  python3 tools/practical/entry/draw.py compare.jsonl OUT.json SEED ACCEPTABLE POOR DROPPED [PREFIX]

A reading counts as added where AFTER offers it at a place of compare-runs and BEFORE does not, and as dropped the
other way round; an added reading is acceptable where the bench's verdict on the whole label is right, written
differently or defensible, and poor otherwise. Each side is drawn as tools/practical/r68/draw.py draws one, going
round the collections of `tune`, each piece at most once per side, each place weighted by its frames; the sides
are then shuffled together and named E001, E002, ... (or with PREFIX in place of E). Write the judges' texts with
tools/practical/r66/texts.py OUT.json WORK_DIR TEXT_DIR PLACES.json.
"""

import json
import pathlib
import random
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "r68"))
from draw import draw, rows_of, summary  # noqa: E402

ACCEPTABLE = {"right", "written differently", "defensible"}


def main():
    path, out, seed = sys.argv[1], sys.argv[2], int(sys.argv[3])
    counts = [int(n) for n in sys.argv[4:7]]
    prefix = sys.argv[7] if len(sys.argv) > 7 else "E"
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    pieces = manifest["pieces"] if isinstance(manifest, dict) else manifest
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in pieces}
    added, dropped = rows_of(path)
    sides = {
        "added acceptable": [r for r in added if r["verdict"] in ACCEPTABLE],
        "added poor": [r for r in added if r["verdict"] not in ACCEPTABLE],
        "dropped": dropped,
    }
    rng = random.Random(seed)
    sample = []
    for (side, rows), count in zip(sides.items(), counts):
        summary(side, rows)
        sample += [{**r, "layer": "chord", "side": side} for r in draw(rows, collection, rng, count)]
    rng.shuffle(sample)
    for index, place in enumerate(sample, 1):
        place["name"] = f"{prefix}{index:03d}"
    pathlib.Path(out).write_text(json.dumps(sample, indent=1, ensure_ascii=False) + "\n")
    print(len(sample), "places")


if __name__ == "__main__":
    main()
