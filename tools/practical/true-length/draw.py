"""Draws a blind sample of the readings offered whose verdict moved when each came to be judged with every way in which it
went on from the moment (verdict scheme 8, docs/measures.md, "A reading offered, judged as a reading of the piece"), in the
format that tools/practical/natures/texts.py reads.

The input is three runs of one engine: judged by scheme 7, by scheme 8, and by a trial that also judged each reading with
every other history merged into its state before the moment. The trial was not kept: the readings that only it made
acceptable were judged wrong as often as those left unexplained. The readings are those offered two bars after the moment, the point up to which the
judges read. Each place is one reading at one frame, put in one of the groups below. Within a group every frame has the
same chance, each piece is drawn at most once, and the groups are then shuffled together and named T01, T02, ...

usage: python3 tools/practical/true-length/draw.py SCHEME7.json SCHEME8.json TRIAL.json OUT.json
"""

import collections
import json
import pathlib
import random
import sys

FRAME = 0.125
COUNT = 16
ACCEPTABLE = "rwd"


def frames(run):
    """Returns, by piece, the readings offered at each frame, each with the letter of its verdict."""
    pieces = {}
    for piece in json.loads(pathlib.Path(run).read_text())["pieces"]:
        lists = piece["judged"]["two_bars"]["lists"]
        at = pieces.setdefault(piece["id"], {})
        for entry in lists["runs"]:
            span, offers = entry.split(" ", 1)
            first, length = map(int, span.split("+"))
            offered = (
                []
                if offers == "-"
                else [(lists["readings"][int(o[:-3])].split("|")[0], o[-3]) for o in offers.split(",")]
            )
            for frame in range(first, first + length):
                at[frame] = offered
    return pieces


def group_of(old, after, new):
    if old not in ACCEPTABLE and after in ACCEPTABLE:
        return "acceptable by what follows"
    if after not in ACCEPTABLE and new in ACCEPTABLE:
        return "acceptable by another history"
    if old == after == new == "u":
        return "unexplained by both"
    if old == after == new == "d":
        return "defensible by both"
    return None


def main():
    old, after, new = (frames(run) for run in sys.argv[1:4])
    groups = collections.defaultdict(lambda: collections.defaultdict(list))
    for piece in sorted(after):
        for frame, offered in after[piece].items():
            for rank, reading in enumerate(offered):
                verdicts = [run[piece][frame][rank][1] for run in (old, after, new)]
                if group := group_of(*verdicts):
                    groups[group][piece].append((frame, rank, reading[0], verdicts))
    rng, places = random.Random(8), []
    for group, pieces in sorted(groups.items()):
        names, weights = list(pieces), [len(found) for found in pieces.values()]
        drawn = []
        while len(drawn) < min(COUNT, len(names)):
            piece = rng.choices(names, weights)[0]
            if piece in drawn:
                continue
            drawn.append(piece)
            frame, rank, reading, verdicts = rng.choice(pieces[piece])
            places.append(
                {
                    "piece": piece,
                    "time": frame * FRAME,
                    "frame": frame,
                    "rank": rank,
                    "layer": "chord",
                    "judged": reading,
                    "group": group,
                    "verdicts": verdicts,
                }
            )
    rng.shuffle(places)
    for index, place in enumerate(places):
        place["name"] = f"T{index + 1:02}"
    pathlib.Path(sys.argv[4]).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    print(collections.Counter(place["group"] for place in places))


if __name__ == "__main__":
    main()
