"""Draws a blind sample of the chords and the whole readings offered at the end of the piece that differ from the expert's
in their chord, by how they differ and by whether an older rule and a newer one make each defensible, to check the newer
rule on places that did not suggest it. The format is the one tools/practical/natures/texts.py reads.

The rules differ in the verdicts only, so both runs offer the same. OLD.json is the bench run saved under the older rule.
NEW_DIR was written by a trial build of the newer one (dump.patch) at HARMO_DUMP, one file for each piece: for each run of
frames, each reading (W) and each chord by layer (C) offered, with its verdict and how it stands to each expert's label
(`rows`). Each place is one of them at one frame. Within
a group every frame has the same chance, and each piece is drawn at most once. Places within 16 quarter notes of one judged
in an earlier sample are left out.

usage: python3 tools/practical/defensible/draw.py OLD.json NEW_DIR PLAN.json OUT.json

PLAN.json: {"seed": N, "prefix": "D", "layer": "C" | "W", "after_first": bool,
            "groups": [{"name": ..., "count": N, "old": "d", "new": "u", "rel": "toLT|toV", "bass": "same", "thin": "0"}, ...]}
Each condition is a regular expression matched whole; a place falls in the first group it matches.
"""

import collections
import glob
import json
import pathlib
import random
import re
import sys

FRAME = 0.125
NEAR = int(16 / FRAME)
FACTS = [
    "rel",
    "samekey",
    "bass",
    "thin",
    "rootnow",
    "rootrun",
    "ninthnow",
    "sevnow",
    "sevrun",
    "sevend",
    "length",
]


def rows(path):
    """Yields (first frame, frames, layer, rank, name, verdict letters, kind, facts) for each thing offered."""
    for line in pathlib.Path(path).read_text().splitlines():
        span, *items = line.rstrip("\n").split("\t")
        first, length = map(int, span.split("+"))
        for item in items:
            layer, rank, name, letters, kind, facts = item.split(";")
            facts = [dict(zip(FACTS, text.split(","))) for text in facts.split("/") if text]
            if facts:
                near = next((f for f in facts if f["rel"] != "other"), facts[0])
                yield first, length, layer, int(rank), name, letters, kind, near


def verdicts(piece):
    """Returns the letters of the verdicts on what a piece of a saved run offers at each labelled frame, by layer."""
    judged, at = piece["judged"]["at_end"], {}
    for entry in judged["lists"]["runs"]:
        span, offered = entry.split(" ", 1)
        first, length = map(int, span.split("+"))
        letters = "" if offered == "-" else "".join(offer[-3] for offer in offered.split(","))
        at.update({(frame, "W"): letters for frame in range(first, first + length)})
    for entry in judged["layers"].get("moments", []):
        span, _, letters = entry.split(" ")
        first, length = map(int, span.split("+"))
        at.update({(frame, "C"): letters.strip("-") for frame in range(first, first + length)})
    return at


def judged_before():
    frames = collections.defaultdict(list)
    for path in glob.glob("tools/practical/**/*sample*.json", recursive=True):
        places = json.loads(pathlib.Path(path).read_text())
        for place in places if isinstance(places, list) else []:
            if isinstance(place, dict) and "piece" in place and "time" in place:
                frames[place["piece"]].append(int(place["time"] / FRAME))
    return frames


def main():
    old = {piece["id"]: piece for piece in json.loads(pathlib.Path(sys.argv[1]).read_text())["pieces"]}
    plan = json.loads(pathlib.Path(sys.argv[3]).read_text())
    before = judged_before()
    found = collections.defaultdict(lambda: collections.defaultdict(list))
    shares, total = collections.Counter(), 0
    for path in sorted(pathlib.Path(sys.argv[2]).glob("*.tsv")):
        piece, before_letters = path.stem, verdicts(old[path.stem])
        for first, length, layer, rank, name, letters, kind, facts in rows(path):
            if layer != plan["layer"] or (plan["after_first"] and rank == 0):
                continue
            total += length
            for frame in range(first, first + length):
                place = {**facts, "old": before_letters[frame, layer][rank], "new": letters[0], "kind": kind}
                group = next(
                    (
                        g["name"]
                        for g in plan["groups"]
                        if all(re.fullmatch(v, place[k]) for k, v in g.items() if k not in ("name", "count"))
                    ),
                    None,
                )
                if group:
                    shares[group] += 1
                    if not any(abs(frame - other) < NEAR for other in before[piece]):
                        found[group][piece].append((frame, rank, name, facts))
    rng, places = random.Random(plan["seed"]), []
    for group in plan["groups"]:
        pieces = found[group["name"]]
        names, weights, drawn = list(pieces), [len(f) for f in pieces.values()], set()
        while len(drawn) < min(group["count"], len(names)):
            piece = rng.choices(names, weights)[0]
            if piece in drawn:
                continue
            drawn.add(piece)
            frame, rank, name, facts = rng.choice(pieces[piece])
            places.append(
                {
                    "piece": piece,
                    "time": frame * FRAME,
                    "frame": frame,
                    "rank": rank,
                    "layer": "chord",
                    "judged": name.split("|")[0],
                    "group": group["name"],
                    "facts": facts,
                }
            )
    rng.shuffle(places)
    for number, place in enumerate(places):
        place["name"] = f"{plan['prefix']}{number + 1:03}"
    out = pathlib.Path(sys.argv[4])
    out.write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    out.with_name(out.stem + "_shares.json").write_text(
        json.dumps({name: count / total for name, count in shares.items()}, indent=1) + "\n"
    )
    for group in plan["groups"]:
        name = group["name"]
        drawn = sum(p["group"] == name for p in places)
        print(
            f"{name:<52} {100 * shares[name] / total:6.2f}% of what is offered, {len(found[name]):4} pieces, {drawn} drawn"
        )


if __name__ == "__main__":
    main()
