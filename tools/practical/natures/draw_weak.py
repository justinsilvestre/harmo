"""Draws a blind sample of the places whose verdict moved when three relations were narrowed after the first judged
sample of this folder: the relative key, a brief chord left inside the chord around it (the level of detail), and
another chord where the notes state no chord. The input is two dumps of the verdicts on every reading offered on
the pieces benched (`tune` and the test collections), before and after, as draw.py describes; each place is a frame
whose category changed, grouped by the kind or relation that decided it before and by its category after.

usage: python3 tools/practical/natures/draw_weak.py BEFORE.tsv AFTER.tsv OUT.json [SEED [COUNT [GROUP [PREFIX]]]]

GROUP, if given, draws only that group; PREFIX names the places (W by default).
"""

import collections
import json
import pathlib
import random
import sys

from draw import FRAME, moved, runs_of

# Groups of fewer frames than this, a few dozen places on all of `tune`, are listed but not drawn.
MINIMUM = 1000


def group_of(old, new):
    """Returns the group of a stretch from its verdicts before and after, each (category, kind, relation)."""
    category, kind, relation = old
    if kind == "key-relative":
        return f"relative key: {category} to {new[0]}"
    if relation == "detail" and category == "defensible":
        return f"level of detail: defensible to {new[0]}"
    if kind == "chord-implied":
        return f"implied harmony: defensible to {new[0]}"
    return None


def main():
    before = runs_of(sys.argv[1])
    after = runs_of(sys.argv[2], {piece for piece, _ in before})
    seed = int(sys.argv[4]) if len(sys.argv) > 4 else 70
    count = int(sys.argv[5]) if len(sys.argv) > 5 else 16
    groups = collections.defaultdict(list)
    for (piece, rank), start, end, old, new in moved(before, after):
        group = group_of(old[3:], new[3:])
        if group:
            groups[group].append((piece, rank, start, end, old, new))
    for group, stretches in sorted(groups.items()):
        print(f"{group}: {sum(end - start for _, _, start, end, _, _ in stretches)} frames")
    rng = random.Random(seed)
    places = []
    sizes = {
        group: sum(end - start for _, _, start, end, _, _ in stretches) for group, stretches in groups.items()
    }
    only = sys.argv[6] if len(sys.argv) > 6 else None
    for group in sorted(group for group, size in sizes.items() if size >= MINIMUM and only in (None, group)):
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
        place["name"] = f"{sys.argv[7] if len(sys.argv) > 7 else 'W'}{index + 1:03}"
    pathlib.Path(sys.argv[3]).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    print(collections.Counter(place["group"] for place in places))


main()
