"""Counts the judges' verdicts on the readings offered after the first, by their verdict group, and derives the weight
of a poor reading against an acceptable one for the earned rule, by which the
bench excused a rise in doubtful readings until that rule was dropped. The samples stand as evidence.

A reading's worth to a listener is taken as +1 where judged plausible ("same" or "another hearing"), -1 where judged
wrong, and 0 where judged "less usual" or, for keys and chords offered by layer, "doubtful"; places whose expert label was judged questionable are left out. The worth of
an acceptable and of a poor reading offered after the first is the mean of its groups' worths, weighted by each
group's share of those readings on `tune`, given as frames per group (right and written differently are taken as
plausible, since they are an expert's label or say the same by another convention). The weight is the number of
acceptable readings whose worth makes up for one poor reading: -worth(poor) / worth(acceptable). Its interval comes
from resampling the places within each group. Where the acceptable readings come out worth nothing or less, no number of
them makes up for a poor one, so the weight is infinite. For comparison it also prints the weight with "less usual" (or
"doubtful") counted as half wrong and as wrong. A group with no share is left out.

usage: python3 tools/practical/earned/score.py SAMPLE.json VERDICTS_DIR right=N written=N defensible=N tendency=N
       unexplained=N
"""

import collections
import json
import math
import pathlib
import random
import sys

WORTH = {"same": 1, "another hearing": 1, "plausible": 1, "less usual": 0, "doubtful": 0, "wrong": -1}
LESS_USUAL = {"neutral": 0, "half wrong": -0.5, "wrong": -1}
VERDICTS = ["same", "another hearing", "plausible", "less usual", "doubtful", "wrong", "expert questionable"]
HELD = ("less usual", "doubtful")


def main():
    sample = {place["name"]: place for place in json.loads(pathlib.Path(sys.argv[1]).read_text())}
    shares = {key: float(value) for key, value in (arg.split("=") for arg in sys.argv[3:])}
    judged = collections.defaultdict(list)
    for path in sorted(pathlib.Path(sys.argv[2]).glob("*.json")):
        for answer in json.loads(path.read_text()):
            judged[answer["name"]].append(answer["verdict"])
    by_group = collections.defaultdict(collections.Counter)
    places = collections.defaultdict(list)
    agreed = collections.Counter()
    for name, verdicts in judged.items():
        group = sample[name]["group"]
        by_group[group].update(verdicts)
        places[group].append(verdicts)
        agreed[group] += len(set(verdicts)) == 1
    print(f"{'group':<14}" + "".join(f"{v:>21}" for v in VERDICTS) + f"{'places agreed':>15}")
    for group, counts in sorted(by_group.items()):
        cells = "".join(f"{counts[v]:>21}" for v in VERDICTS)
        print(f"{group:<14}{cells}{agreed[group]:>8} of {len(places[group])}")

    def worth(group_places, less_usual=0):
        values = [
            WORTH[v] if v not in HELD else less_usual
            for verdicts in group_places
            for v in verdicts
            if v in WORTH
        ]
        return sum(values) / len(values)

    def weight(drawn, less_usual=0):
        worths = {group: worth(drawn[group], less_usual) for group in drawn}
        worths.update(right=1.0, written=1.0)

        def mean(groups):
            groups = [g for g in groups if shares.get(g, 0) > 0]
            return sum(shares[g] * worths[g] for g in groups) / sum(shares[g] for g in groups)

        acceptable, poor = mean(["right", "written", "defensible"]), mean(["tendency", "unexplained"])
        return acceptable, poor, -poor / acceptable if acceptable > 0 else math.inf

    acceptable, poor, point = weight(places)
    print()
    for group in sorted(places):
        print(f"worth of {group}: {worth(places[group]):+.3f}")
    print(f"worth of an acceptable reading: {acceptable:+.3f}; of a poor one: {poor:+.3f}")
    rng = random.Random(1)
    resampled = sorted(
        weight({g: [rng.choice(p) for _ in p] for g, p in places.items()})[2] for _ in range(2000)
    )
    print(
        f"weight of a poor reading: {point:.2f} (95% interval {resampled[50]:.2f} to {resampled[1949]:.2f})"
    )
    for name, value in LESS_USUAL.items():
        print(f"  with less usual counted {name}: {weight(places, value)[2]:.2f}")


main()
