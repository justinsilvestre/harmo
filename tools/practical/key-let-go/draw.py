"""Draws a blind sample of the readings that withholding readings in a key the music has left
(docs/design/listener-state.md, decision 59) drops, with those kept beside them, and the places where it loses the
last acceptable reading.

As tools/practical/key-to-come/draw.py, which draws the readings that decision 6 adds and drops, with two
differences: only the dropped and the kept readings are drawn, since the decision adds none; and the places where
the decision loses the last acceptable reading are drawn too (at most COUNT_LOST, one per piece first), the lost
reading being the first one the run without the decision offered that is acceptable and that is gone.

usage (from the repository root):
  ./target/release/harmo compare-runs BEFORE.json AFTER.json --json > compare.jsonl
  python3 tools/practical/key-let-go/draw.py compare.jsonl DIR SEED COUNT_PER_SIDE COUNT_LOST

It writes DIR/sample.json (every place, with its side and, for a lost one, the name it had in DIR/lost.json) and
DIR/lost.json (the lost places, named M001 on). The places are named L001 on, shuffled, the lost ones among them.
A judge reads places.json and text/, which are made from sample.json as tools/practical/natures/texts.py does
with AFTER set to 24 (and its header saying 24 quarter notes):
  python3 tools/practical/key-let-go/texts.py DIR/sample.json WORK_DIR DIR/text DIR/places.json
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


def lost_of(path):
    """Returns the places where the run without the decision offers an acceptable reading and the run with it none."""
    acceptable = lambda reading: (
        VERDICTS[reading.rsplit(" ", 1)[1][0]] in ("right", "written differently", "defensible")
    )
    lost = []
    for line in pathlib.Path(path).read_text().splitlines():
        row = json.loads(line)
        if (
            "piece" not in row
            or any(map(acceptable, row["after"]))
            or not any(map(acceptable, row["before"]))
        ):
            continue
        label, letters = next(r for r in row["before"] if acceptable(r)).rsplit(" ", 1)
        place = {k: row[k] for k in ("piece", "place", "first_frame", "frames")}
        judged = {"judged": label, "verdict": VERDICTS[letters[0]], "layer": "chord"}
        lost.append(
            {**place, "time": row["first_frame"] / 8, "first": row["after"][0].rsplit(" ", 1)[0], **judged}
        )
    return lost


def main():
    path, out = sys.argv[1], pathlib.Path(sys.argv[2])
    seed, count, count_lost = int(sys.argv[3]), int(sys.argv[4]), int(sys.argv[5])
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    manifest = manifest["pieces"] if isinstance(manifest, dict) else manifest
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in manifest}
    _, dropped = rows_of(path, None)
    sides = {"dropped": dropped, "kept": kept_of(path), "lost": lost_of(path)}
    rng = random.Random(seed)
    sample = {}
    for side, rows in sides.items():
        summary(side, rows)
        sample[side] = [
            {**row, "side": side}
            for row in draw_more(rows, collection, rng, count_lost if side == "lost" else count)
        ]
    lost = sample.pop("lost")
    for index, place in enumerate(lost, 1):
        place["name"] = f"M{index:03d}"
    everything = (
        sample["dropped"] + sample["kept"] + [{**place, "lost_name": place["name"]} for place in lost]
    )
    rng.shuffle(everything)
    for index, place in enumerate(everything, 1):
        place["name"] = f"L{index:03d}"
    out.joinpath("sample.json").write_text(json.dumps(everything, indent=1, ensure_ascii=False) + "\n")
    out.joinpath("lost.json").write_text(json.dumps(lost, indent=1, ensure_ascii=False) + "\n")
    print(len(everything), "places,", len(lost), "of them lost")


main()
