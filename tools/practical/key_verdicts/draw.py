"""Draws a blind sample of the keys offered by layer whose verdict on the key alone a change to the
key verdicts moved, to check the change (docs/measures.md, "Rules for the rules").

The inputs are `harmo probe-layer-offers --set tune` before and after the change. A key offered at a
slice whose verdict differs between the two is a candidate, put in a group by the pair of verdicts,
such as `defensible>unexplained`. CAUSES, if given, is a file of lines
`piece<TAB>time<TAB>key<TAB>cause` that names the condition that moved each candidate, and the group
then adds the cause, such as `defensible>unexplained:cadence`. Within a group every labelled frame
has the same chance, each piece is drawn at most once, and the moment is the slice's start.

usage: python3 tools/practical/key_verdicts/draw.py BEFORE.jsonl AFTER.jsonl OUT.json SEED GROUP=COUNT...
       [--causes CAUSES.tsv]
"""

import collections
import json
import pathlib
import random
import sys


def load(path):
    rows = {}
    for line in pathlib.Path(path).read_text().splitlines():
        row = json.loads(line)
        rows[(row["piece"], round(row["time"], 4))] = row
    return rows


def main():
    args = sys.argv[1:]
    causes = {}
    if "--causes" in args:
        at = args.index("--causes")
        for line in pathlib.Path(args[at + 1]).read_text().splitlines():
            piece, time, key, cause = line.rstrip("\n").split("\t")
            causes[(piece, round(float(time), 4), key)] = cause
        del args[at : at + 2]
    before, after, out, seed = load(args[0]), load(args[1]), args[2], int(args[3])
    counts = {group: int(n) for group, n in (arg.split("=") for arg in args[4:])}
    groups, frames = collections.defaultdict(list), collections.Counter()
    for place, row in after.items():
        old = {offer["name"]: offer["verdict"] for offer in before.get(place, {"keys": []})["keys"]}
        for offer in row["keys"]:
            was = old.get(offer["name"])
            if was and was != offer["verdict"]:
                cause = causes.get((row["piece"], round(row["time"], 4), offer["name"]))
                group = f"{was}>{offer['verdict']}" + (f":{cause}" if cause else "")
                groups[group].append((row, offer["name"]))
                frames[group] += row["frames"]
    print("frames moved:", dict(frames))
    rng = random.Random(seed)
    places = []
    for group, count in counts.items():
        candidates, drawn, pieces = groups[group], [], set()
        weights = [row["frames"] for row, _ in candidates]
        while len(drawn) < count and len(pieces) < len({row["piece"] for row, _ in candidates}):
            row, name = rng.choices(candidates, weights)[0]
            if row["piece"] in pieces:
                continue
            pieces.add(row["piece"])
            drawn.append(
                {
                    "piece": row["piece"],
                    "time": row["time"],
                    "frame": row["first_frame"],
                    "layer": "key",
                    "judged": name,
                    "group": group,
                }
            )
        places += drawn
    rng.shuffle(places)
    for index, place in enumerate(places):
        place["name"] = f"V{index + 1:03}"
    with open(out, "w") as file:
        file.write(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    print(collections.Counter(place["group"] for place in places))


if __name__ == "__main__":
    main()
