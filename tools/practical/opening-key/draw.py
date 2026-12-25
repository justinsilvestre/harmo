"""Draws a blind sample of the readings that settling the opening on two keys (docs/design/listener-state.md,
decisions 61 and 62) adds and drops, with readings kept beside those added.

As tools/practical/listener/draw.py, with four differences:
- each side is drawn by verdict, as QUOTAS says, so that it holds enough of the readings that decide: the acceptable
  ones dropped, and the doubtful ones added;
- half of each quota comes from the songs and the textbooks, where doubtful readings rose, and half from the rest;
- no piece is drawn from twice, and within each half the collections are taken in turn;
- the kept readings are drawn from the places where a reading was added.

usage (from the repository root):
  ./target/release/harmo compare-runs BEFORE.json AFTER.json --json > compare.jsonl
  python3 tools/practical/opening-key/draw.py compare.jsonl DIR SEED

It writes DIR/sample.json: every place, named W001 on in a shuffled order, with its side. A judge reads places.json,
text/ and judging.txt, which do not tell the side (texts.py).
"""

import json
import pathlib
import random
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent.parent / "listener"))
from draw import VERDICTS, rows_of, summary

ACCEPTABLE = ("right", "written differently", "defensible")
WHERE_DOUBTFUL_ROSE = ("tune-openscore-liedercorpus", "tune-textbooks")
# How many readings to draw of each side: the acceptable ones, and the others.
QUOTAS = {"added": (8, 16), "dropped": (10, 14), "kept": (8, 8)}


def kept_beside_added(path, added):
    """Returns the readings offered in both runs where the later one adds a reading."""
    places = {(row["piece"], row["first_frame"]) for row in added}
    kept = []
    for line in pathlib.Path(path).read_text().splitlines():
        row = json.loads(line)
        if "piece" not in row or (row["piece"], row["first_frame"]) not in places:
            continue
        for reading in sorted(set(row["before"]) & set(row["after"])):
            label, letters = reading.rsplit(" ", 1)
            place = {key: row[key] for key in ("piece", "place", "first_frame", "frames")}
            judged = {"judged": label, "verdict": VERDICTS[letters[0]], "layer": "chord"}
            kept.append({**place, "time": row["first_frame"] / 8, **judged})
    return kept


def draw_quota(rows, count, rng, used):
    """Draws `count` readings, a new piece each time while there is one, taking the collections in turn."""
    collections = sorted({row["collection"] for row in rows})
    rng.shuffle(collections)
    drawn = []
    while len(drawn) < count:
        before = len(drawn)
        for collection in collections:
            rest = [row for row in rows if row["collection"] == collection and row not in drawn]
            fresh = [row for row in rest if row["piece"] not in used]
            if not fresh or len(drawn) == count:
                continue
            # A piece is drawn before a reading in it, so that a long piece is no likelier than a short one.
            piece = rng.choice(sorted({row["piece"] for row in fresh}))
            of_piece = [row for row in fresh if row["piece"] == piece]
            drawn.append(rng.choices(of_piece, weights=[row["frames"] for row in of_piece])[0])
            used.add(piece)
        if len(drawn) == before:
            break
    return drawn


def draw_side(rows, quotas, collection, rng, used):
    rows = [{**row, "collection": collection[row["piece"]]} for row in rows]
    drawn = []
    for wanted, count in zip((True, False), quotas):
        of_verdict = [row for row in rows if (row["verdict"] in ACCEPTABLE) == wanted]
        rose = [row for row in of_verdict if row["collection"] in WHERE_DOUBTFUL_ROSE]
        rest = [row for row in of_verdict if row["collection"] not in WHERE_DOUBTFUL_ROSE]
        drawn += draw_quota(rose, count // 2, rng, used)
        drawn += draw_quota(rest, count - count // 2, rng, used)
    return drawn


def draw_sample(quotas, letter):
    """Draws the sample that the command line asks for, its places named with the letter."""
    path, out, seed = sys.argv[1], pathlib.Path(sys.argv[2]), int(sys.argv[3])
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in manifest}
    added, dropped = rows_of(path, None)
    sides = {"added": added, "dropped": dropped, "kept": kept_beside_added(path, added)}
    rng, used, sample = random.Random(seed), set(), []
    for side, rows in sides.items():
        summary(side, rows)
        drawn = draw_side(rows, quotas[side], collection, rng, used)
        sample += [{**row, "side": side} for row in drawn]
    rng.shuffle(sample)
    for index, place in enumerate(sample, 1):
        place["name"] = f"{letter}{index:03d}"
    out.joinpath("sample.json").write_text(json.dumps(sample, indent=1, ensure_ascii=False) + "\n")
    print(len(sample), "places in", len(used), "pieces")


if __name__ == "__main__":
    draw_sample(QUOTAS, "W")
