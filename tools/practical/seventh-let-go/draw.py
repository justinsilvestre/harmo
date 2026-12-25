"""Draws a blind sample of the readings changed where a seventh chord goes on as its triad once its root or seventh has
moved on by step (docs/design/listener-state.md, decision 65).

As tools/practical/key-let-go/draw.py, which draws the readings dropped, those kept beside them and the places where the
last acceptable reading is lost, with two sides more: "added", the readings offered with the decision alone, and "key",
those of them in a key in which nothing was offered at the moment before. From the readings dropped, only seventh chords
are drawn, the ones the decision acts on.

usage (from the repository root):
  ./target/release/harmo compare-runs BEFORE.json AFTER.json --json > compare.jsonl
  python3 tools/practical/seventh-let-go/draw.py compare.jsonl DIR SEED
  python3 tools/practical/key-let-go/texts.py DIR/sample.json WORK_DIR DIR/text DIR/places.json

It writes DIR/sample.json, every place with its side, named G001 on and shuffled.
"""

import json
import pathlib
import random
import re
import sys

PRACTICAL = pathlib.Path(__file__).parent.parent
sys.path.insert(0, str(PRACTICAL / "listener"))
from draw import VERDICTS, draw_more, rows_of, summary

COUNTS = {"dropped": 24, "added": 12, "key": 8, "kept": 16, "lost": 8}
SEVENTH = re.compile(r"[a-zA-Zø+](7|65|43|2)(/|$)")
GOOD = ("right", "written differently", "defensible")


def key_of(label):
    return label.split(":")[0]


def rows(path):
    """Returns, for each place that differs, its row and its readings before and after, each with its verdict."""
    for line in pathlib.Path(path).read_text().splitlines():
        row = json.loads(line)
        if "piece" in row:
            read = lambda side, row=row: {
                label: VERDICTS[letters[0]] for label, letters in (r.rsplit(" ", 1) for r in row[side])
            }
            yield row, read("before"), read("after")


def placed(row, first, label, verdict):
    place = {k: row[k] for k in ("piece", "place", "first_frame", "frames")}
    return {
        **place,
        "time": row["first_frame"] / 8,
        "first": first,
        "judged": label,
        "verdict": verdict,
        "layer": "chord",
    }


def main():
    path, out, seed = sys.argv[1], pathlib.Path(sys.argv[2]), int(sys.argv[3])
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    pieces = manifest["pieces"] if isinstance(manifest, dict) else manifest
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in pieces}
    added, dropped = rows_of(path, None)
    sides = {"dropped": [r for r in dropped if SEVENTH.search(r["judged"])], "added": added}
    sides |= {"key": [], "kept": [], "lost": []}
    for row, before, after in rows(path):
        keys = {key_of(label) for label in before}
        for label, verdict in after.items():
            if key_of(label) not in keys:
                sides["key"].append(placed(row, next(iter(after)), label, verdict))
            if label in before and label != next(iter(after)) and set(before) - set(after):
                sides["kept"].append(placed(row, next(iter(after)), label, verdict))
        good = [label for label, verdict in before.items() if verdict in GOOD]
        if good and not any(verdict in GOOD for verdict in after.values()):
            sides["lost"].append(placed(row, next(iter(after), ""), good[0], before[good[0]]))
    rng = random.Random(seed)
    sample = []
    for side, of_side in sides.items():
        summary(side, of_side)
        sample += [{**r, "side": side} for r in draw_more(of_side, collection, rng, COUNTS[side])]
    rng.shuffle(sample)
    for index, place in enumerate(sample, 1):
        place["name"] = f"G{index:03d}"
    out.mkdir(parents=True, exist_ok=True)
    out.joinpath("sample.json").write_text(json.dumps(sample, indent=1, ensure_ascii=False) + "\n")
    print(len(sample), "places")


main()
