"""Draws a blind sample of the places whose verdict moved when the verdicts came to judge each difference by its
nature (docs/measures.md, "Practical verdicts"), in the format that tools/practical/natures/texts.py reads.

The input is two dumps of the verdicts on every reading offered on `tune`, one line per run of frames over which a
reading keeps its rank, label and verdict: piece, first frame, frames, rank, label, category, kind, relation, tab
separated. One was written by the bench before the change and one after, with the same engine, so that the labels
offered are the same and only the verdicts differ. The dump was a temporary addition to the bench's tally
(crates/harmo-bench/src/practical/tally.rs), not kept; the sample it gave is in sample.json.

Each place is a frame whose verdict changed category, put in one of the groups below by its categories before and
after. Within a group every frame has the same chance, each piece is drawn at most once, and the groups are then
shuffled together and named C001, C002, ...

usage: python3 tools/practical/natures/draw.py BEFORE.tsv AFTER.tsv OUT.json [SEED [COUNT]]
"""

import collections
import json
import pathlib
import random
import sys

FRAME = 0.125

GROUPS = {
    ("written differently", "defensible"): "notation to open question",
    ("written differently", "unexplained"): "notation to no source",
    ("defensible", "tendency"): "open question to tendency",
    ("defensible", "unexplained"): "open question to unexplained",
    ("unexplained", "defensible"): "unexplained to open question",
}


def runs_of(path, pieces=None):
    runs, seen = collections.defaultdict(list), set()
    for line in pathlib.Path(path).read_text().splitlines():
        piece, first, frames, rank, label, category, kind, relation = line.split("\t")
        if (pieces is not None and piece not in pieces) or (piece, first, rank) in seen:
            continue
        seen.add((piece, first, rank))
        runs[(piece, int(rank))].append(
            (int(first), int(first) + int(frames), label, category, kind, relation)
        )
    return {key: sorted(value) for key, value in runs.items()}


def moved(before, after):
    """Yields each stretch where a reading's category differs between the two dumps."""
    for key, old in before.items():
        new, i, j = after.get(key, []), 0, 0
        while i < len(old) and j < len(new):
            start, end = max(old[i][0], new[j][0]), min(old[i][1], new[j][1])
            if start < end and old[i][3] != new[j][3]:
                yield key, start, end, old[i], new[j]
            if old[i][1] <= new[j][1]:
                i += 1
            else:
                j += 1


def main():
    before = runs_of(sys.argv[1])
    after = runs_of(sys.argv[2], {piece for piece, _ in before})
    seed = int(sys.argv[4]) if len(sys.argv) > 4 else 69
    count = int(sys.argv[5]) if len(sys.argv) > 5 else 16
    groups = collections.defaultdict(list)
    for (piece, rank), start, end, old, new in moved(before, after):
        group = GROUPS.get((old[3], new[3]))
        if group:
            groups[group].append((piece, rank, start, end, old, new))
    rng = random.Random(seed)
    places = []
    for group in GROUPS.values():
        stretches, drawn, pieces = groups[group], [], set()
        weights = [end - start for _, _, start, end, _, _ in stretches]
        while len(drawn) < count and len(pieces) < len({s[0] for s in stretches}):
            piece, rank, start, end, old, new = rng.choices(stretches, weights)[0]
            if piece in pieces:
                continue
            pieces.add(piece)
            frame = rng.randrange(start, end)
            drawn.append(
                {
                    "piece": piece,
                    "time": frame * FRAME,
                    "frame": frame,
                    "rank": rank,
                    "layer": "chord",
                    "judged": old[2],
                    "group": group,
                    "before": list(old[3:]),
                    "after": list(new[3:]),
                }
            )
        places += drawn
    rng.shuffle(places)
    for index, place in enumerate(places):
        place["name"] = f"C{index + 1:03}"
    pathlib.Path(sys.argv[3]).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    print(collections.Counter(place["group"] for place in places))


if __name__ == "__main__":
    main()
