"""Draws a blind sample of the readings offered at the end of the piece, by which of several rules for judging them make each
acceptable, in the format that tools/practical/natures/texts.py reads.

The rules differ in the ways on that count, or in what a verdict asks of them; the engine is the same, so each run offers the
same readings. Each place is one reading at one frame. A group is named by a pattern over the runs in the order given: `Y`
where the run makes the reading acceptable, `-` where it doesn't, `?` where either will do; and by the kind of verdict it has
in one of the tables of kinds, the first unless the group names another (a regular expression, matched whole). Within a group every frame has the same chance, and
each piece is drawn at most once. Places near one judged in an earlier sample are left out, so that a sample that tests a rule
holds none of the places that suggested it. The groups are then shuffled together and named.

usage: python3 tools/practical/ways-on/draw.py PLAN.json OUT.json

PLAN.json: {"seed": N, "prefix": "W", "layer": "whole" | "key", "runs": [RUN.json, ...], "kinds": [DIR, ...],
            "judged": [SAMPLE.json, ...],
            "groups": [{"name": ..., "pattern": "Y-?", "kind": "key-tonicization", "table": 0, "count": 16}, ...]}
"""

import collections
import json
import pathlib
import random
import re
import sys

FRAME = 0.125
ACCEPTABLE = "rwd"
# How near a place judged before is left out, in frames: the bars before the moment and up to the judging point that a judge
# reads, 8 quarter notes each.
NEAR = int(16 / FRAME)
RELATIONS = ["same", "respelled", "placement", "tonicization", "relative", "parallel", "unexplained"]
CREDITS = [
    "exact",
    "seventh",
    "inversion",
    "applied",
    "tonicization",
    "pivot",
    "rootless",
    "pedal",
    "pedal-chord",
    "held-bass",
    "bass",
    "arpeggio",
    "detail",
    "six-four",
    "dominant",
    "timing",
]


def lists_of(piece):
    """Returns the readings offered at each frame, each with the letter of its verdict on each layer."""
    lists, at = piece["judged"]["at_end"]["lists"], {}
    for entry in lists["runs"]:
        span, offers = entry.split(" ", 1)
        first, length = map(int, span.split("+"))
        offered = [] if offers == "-" else [(int(o[:-3]), o[-3:]) for o in offers.split(",")]
        for frame in range(first, first + length):
            at[frame] = offered
    return lists["readings"], at


def kind_of(reading, layer):
    """Returns the kind of a verdict, with the relation on the whole label that it rests on where there is one, or for the
    key alone the relation of the keys."""
    _, kind, numbers, _ = reading.split(";")
    if layer == "key":
        relation = int(numbers) // 100
        return RELATIONS[relation] if relation < len(RELATIONS) else "none"
    credit = int(numbers) % 100
    return f"{kind}:{CREDITS[credit]}" if kind in ("open", "equivalent", "equivalent-second") else kind


def kinds_of(folder, piece, layer):
    """Returns the kind of the verdict on each reading offered at each frame."""
    at = {}
    for line in (pathlib.Path(folder) / f"{piece}.end.tsv").read_text().splitlines():
        span, *readings = line.split("\t")
        first, length = map(int, span.split("+"))
        for frame in range(first, first + length):
            at[frame] = [kind_of(r, layer) for r in readings if r]
    return at


def matches(pattern, found):
    return all(p in ("?", f) for p, f in zip(pattern, found, strict=True))


def judged_before(samples):
    """Returns the frames of the places judged in earlier samples, by piece."""
    frames = collections.defaultdict(list)
    for sample in samples:
        for place in json.loads(pathlib.Path(sample).read_text()):
            frames[place["piece"]].append(place["frame"])
    return frames


def main():
    plan = json.loads(pathlib.Path(sys.argv[1]).read_text())
    layer = ("whole", "key").index(plan["layer"])
    runs = [{p["id"]: p for p in json.loads(pathlib.Path(run).read_text())["pieces"]} for run in plan["runs"]]
    before = judged_before(plan.get("judged", []))
    found = collections.defaultdict(lambda: collections.defaultdict(list))
    shares, total = collections.Counter(), 0
    for piece in sorted(set.intersection(*(set(run) for run in runs))):
        labels, first = lists_of(runs[0][piece])
        others = [lists_of(run[piece])[1] for run in runs[1:]]
        kinds = [kinds_of(folder, piece, plan["layer"]) for folder in plan["kinds"]]
        for frame, offered in first.items():
            total += len(offered)
            for index, (label, letters) in enumerate(offered):
                all_letters = [letters] + [other[frame][index][1] for other in others]
                pattern = "".join("Y" if x[layer] in ACCEPTABLE else "-" for x in all_letters)
                for group in plan["groups"]:
                    kind = kinds[group.get("table", 0)][frame][index]
                    if matches(group["pattern"], pattern) and re.fullmatch(group.get("kind", ".*"), kind):
                        shares[group["name"]] += 1
                        if any(abs(frame - other) < NEAR for other in before[piece]):
                            break
                        found[group["name"]][piece].append((frame, index, labels[label].split("|")[0]))
                        break
    rng, places = random.Random(plan["seed"]), []
    for group in plan["groups"]:
        pieces = found[group["name"]]
        names, weights, drawn = list(pieces), [len(f) for f in pieces.values()], set()
        while len(drawn) < min(group["count"], len(names)):
            piece = rng.choices(names, weights)[0]
            if piece in drawn:
                continue
            drawn.add(piece)
            frame, index, reading = rng.choice(pieces[piece])
            is_key = plan["layer"] == "key"
            places.append(
                {
                    "piece": piece,
                    "time": frame * FRAME,
                    "frame": frame,
                    "rank": index,
                    "layer": "key" if is_key else "chord",
                    "judged": reading.split(":")[0] if is_key else reading,
                    "reading": reading,
                    "group": group["name"],
                }
            )
    rng.shuffle(places)
    for number, place in enumerate(places):
        place["name"] = f"{plan['prefix']}{number + 1:03}"
    pathlib.Path(sys.argv[2]).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    shares = {name: count / total for name, count in shares.items()}
    pathlib.Path(sys.argv[2]).with_name(pathlib.Path(sys.argv[2]).stem + "_shares.json").write_text(
        json.dumps(shares, indent=1) + "\n"
    )
    for group in plan["groups"]:
        name = group["name"]
        drawn = sum(p["group"] == name for p in places)
        print(
            f"{name:<44} {100 * shares.get(name, 0):6.2f}% of the readings, {len(found[name]):4} pieces, {drawn} drawn"
        )


if __name__ == "__main__":
    main()
