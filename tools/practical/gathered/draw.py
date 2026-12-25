"""Draws the blind sample of the readings that a change removes, adds and keeps beside those it removes, for the rule that a
chord whose notes never sound together must have been gathered (decision 60 of docs/design/listener-state.md, since removed).

PLACES.jsonl is what `harmo compare-runs BEFORE.json AFTER.json --json --limit 1000000` prints. Each place is one frame, drawn
with a chance in proportion to how long its stretch lasts, at most one to a piece in each group. The format is the one that
tools/practical/natures/texts.py reads.

usage: python3 tools/practical/gathered/draw.py PLACES.jsonl OUT.json SEED
"""

import json
import pathlib
import random
import sys

FRAME = 0.125
NEAR = 128
COUNTS = {"removed doubtful": 30, "removed acceptable": 30, "added": 10, "kept doubtful": 22}


def is_acceptable(offer):
    return offer.split()[-1][0] in "rwd"


def name(offer):
    return offer.rsplit(" ", 1)[0]


def pools(places):
    """The offers of each group, each with its place."""
    found = {group: [] for group in COUNTS}
    for place in places:
        before = {name(offer): offer for offer in place["before"]}
        after = {name(offer): offer for offer in place["after"]}
        removed = [offer for reading, offer in before.items() if reading not in after]
        for offer in removed:
            found["removed acceptable" if is_acceptable(offer) else "removed doubtful"].append((place, offer))
        found["added"] += [(place, offer) for reading, offer in after.items() if reading not in before]
        if removed:
            kept = [offer for reading, offer in after.items() if reading in before]
            found["kept doubtful"] += [(place, offer) for offer in kept if not is_acceptable(offer)]
    return found


def draw(found, chance):
    sample, used = [], set()
    for group, count in COUNTS.items():
        weights = [place["quarters"] for place, _ in found[group]]
        pieces, tries = set(), 0
        while found[group] and len(pieces) < count and tries < 20000:
            tries += 1
            place, offer = chance.choices(found[group], weights)[0]
            frame = place["first_frame"] + chance.randrange(place["frames"])
            near = (place["piece"], frame // NEAR)
            if place["piece"] in pieces or near in used:
                continue
            pieces.add(place["piece"])
            used.add(near)
            sample.append(
                {
                    "piece": place["piece"],
                    "time": frame * FRAME,
                    "frame": frame,
                    "layer": "chord",
                    "judged": name(offer),
                    "group": group,
                    "verdict": offer.split()[-1],
                }
            )
    chance.shuffle(sample)
    return [{**place, "name": f"G{number:03d}"} for number, place in enumerate(sample, 1)]


def main():
    lines = pathlib.Path(sys.argv[1]).read_text().splitlines()
    places = [place for place in map(json.loads, lines) if "piece" in place]
    sample = draw(pools(places), random.Random(int(sys.argv[3])))
    pathlib.Path(sys.argv[2]).write_text(json.dumps(sample, indent=1, ensure_ascii=False) + "\n")


main()
