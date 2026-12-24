"""Draws a blind sample of the readings whose count the grouping of offered labels into readings changes
(docs/measures.md, "Samples of a change": a change to how readings are counted is sampled from the readings whose
count it changes).

The input is the list of changed readings that count.py writes: for each moment and each reading offered there that
joins labels counted apart before, its labels in the order offered, each with the bench's verdict and the place it
was counted at before. A reading is drawn at random, one per moment and piece, with a fixed seed. Each label of a
reading is marked "kept" where it belongs to the labels counted before that give the reading its verdict now, and
"hidden" where the grouping keeps it from being counted: the labels of the other places counted before.

Readings of more than MAX_LABELS labels (12 by default) are left out, since a judge cannot weigh each of so many
answers; count.py's figures say how much of the count they make up.

usage: python3 tools/practical/listener/one-reading/draw.py CHANGED.json OUT.json SEED COUNT [MAX_LABELS]
"""

import json
import pathlib
import random
import sys

R = "rwdtu"
VERDICTS = {"r": "right", "w": "written differently", "d": "defensible", "t": "tendency", "u": "unexplained"}


def rank(letters):
    return (R.index(letters[0]), R.index(letters[2]), R.index(letters[1]))


def marked(labels):
    """Marks each label kept or hidden: the place counted before whose best label is the reading's best is kept."""
    best_of = {}
    for label, _, letters, place, *_ in labels:
        if place not in best_of or rank(letters) < rank(best_of[place]):
            best_of[place] = letters
    kept = min(best_of, key=lambda place: (rank(best_of[place]), list(best_of).index(place)))
    return [
        {
            "label": label,
            "source": source,
            "verdict": VERDICTS[letters[0]],
            "letters": letters,
            "counted_before_at": int(place),
            "hidden": place != kept,
        }
        for label, source, letters, place, *_ in labels
    ]


def main():
    changed = json.loads(pathlib.Path(sys.argv[1]).read_text())
    seed, count = int(sys.argv[3]), int(sys.argv[4])
    most = int(sys.argv[5]) if len(sys.argv) > 5 else 12
    changed = [reading for reading in changed if len(reading["labels"]) <= most]
    rng = random.Random(seed)
    rng.shuffle(changed)
    sample, seen = [], set()
    for reading in changed:
        place = (reading["piece"], reading["slice"])
        if place in seen:
            continue
        seen.add(place)
        sample.append(
            {
                "name": f"G{len(sample) + 1:03d}",
                "piece": reading["piece"],
                "time": reading["frame"] / 8,
                "first_frame": reading["frame"],
                "labels": marked(reading["labels"]),
            }
        )
        if len(sample) == count:
            break
    pathlib.Path(sys.argv[2]).write_text(json.dumps(sample, indent=1, ensure_ascii=False))
    print(
        len(sample),
        "readings,",
        sum(len(s["labels"]) for s in sample),
        "labels,",
        sum(l["hidden"] for s in sample for l in s["labels"]),
        "hidden",
    )


main()
