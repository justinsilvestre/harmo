"""Draws a blind sample of the readings offered after the first, by their verdict on the whole label, to measure how
often a reading of each verdict is judged plausible or wrong (for the earned rule, since dropped).

The input is the table that `harmo bench --set tune --frames FRAMES.tsv` writes: one row per stretch of labelled
frames where the labels and the readings offered stay the same, the readings offered with their verdict letters on
the whole label, the key and the chord. Each reading after the first is a candidate, put in a group by the letter of
its whole label: d defensible, t against a tendency, u unexplained. Within a group every frame has the same chance,
each piece is drawn at most once, and the groups are then shuffled together and named C001, C002, ...

usage: python3 tools/practical/earned/draw.py FRAMES.tsv OUT.json [SEED [COUNT]]
"""

import collections
import json
import pathlib
import random
import sys

FRAME = 0.125
GROUPS = {"d": "defensible", "t": "tendency", "u": "unexplained"}


def stretches(path):
    """Yields (piece, first frame, frames, rank, label, letters) for each reading offered after the first."""
    lines = pathlib.Path(path).read_text().splitlines()
    for line in lines[1:]:
        cells = line.split("\t")
        piece, first, frames, offered = cells[0], int(cells[1]), int(cells[2]), cells[9]
        for rank, reading in enumerate(offered.split(", ")):
            label, _, letters = reading.rpartition(" ")
            if rank > 0 and label and len(letters) == 3:
                yield piece, first, frames, rank, label, letters


def main():
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 16
    groups = collections.defaultdict(list)
    for stretch in stretches(sys.argv[1]):
        group = GROUPS.get(stretch[5][0])
        if group:
            groups[group].append(stretch)
    rng = random.Random(seed)
    places = []
    for group in GROUPS.values():
        candidates, drawn, pieces = groups[group], [], set()
        weights = [frames for _, _, frames, _, _, _ in candidates]
        while len(drawn) < count and len(pieces) < len({c[0] for c in candidates}):
            piece, first, frames, rank, label, letters = rng.choices(candidates, weights)[0]
            if piece in pieces:
                continue
            pieces.add(piece)
            frame = rng.randrange(first, first + frames)
            drawn.append(
                {
                    "piece": piece,
                    "time": frame * FRAME,
                    "frame": frame,
                    "rank": rank,
                    "layer": "chord",
                    "judged": label,
                    "group": group,
                    "letters": letters,
                }
            )
        places += drawn
    rng.shuffle(places)
    for index, place in enumerate(places):
        place["name"] = f"C{index + 1:03}"
    pathlib.Path(sys.argv[2]).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    print(collections.Counter(place["group"] for place in places))


if __name__ == "__main__":
    main()
