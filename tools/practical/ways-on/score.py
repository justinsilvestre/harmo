"""Counts the judges' verdicts on a sample that draw.py drew, by group, and how often the two judges of a place agree.

usage: python3 tools/practical/ways-on/score.py SAMPLE.json VERDICTS_DIR

After each group: its share of the readings offered on `tune`, and the share of its judgements that call the reading wrong,
with a 95% interval from resampling its places.
"""

import collections
import json
import pathlib
import random
import sys


def main():
    path = pathlib.Path(sys.argv[1])
    sample = {place["name"]: place["group"] for place in json.loads(path.read_text())}
    shares = json.loads(path.with_name(path.stem + "_shares.json").read_text())
    judged = collections.defaultdict(list)
    for file in sorted(pathlib.Path(sys.argv[2]).glob("*.json")):
        for answer in json.loads(file.read_text()):
            judged[answer["name"]].append(answer["verdict"])
    names = collections.Counter(verdict for verdicts in judged.values() for verdict in verdicts)
    order = [
        v
        for v in (
            "same",
            "another hearing",
            "less usual",
            "plausible",
            "doubtful",
            "wrong",
            "expert questionable",
        )
        if names[v]
    ]
    rng = random.Random(1)
    print(f"{'group':<58}{'share':>7}" + "".join(f"{v.split()[0]:>10}" for v in order) + "  agreed    wrong")
    for group in dict.fromkeys(sorted(sample.values())):
        places = [judged[name] for name in sample if sample[name] == group and name in judged]
        if not places:
            continue
        counts = collections.Counter(verdict for verdicts in places for verdict in verdicts)
        agreed = sum(len(set(verdicts)) == 1 for verdicts in places)

        def rate(chosen):
            return sum(v.count("wrong") for v in chosen) / sum(len(v) for v in chosen)

        draws = sorted(rate(rng.choices(places, k=len(places))) for _ in range(2000))
        print(
            f"{group:<58}{100 * shares[group]:6.2f}%"
            + "".join(f"{counts[v]:>10}" for v in order)
            + f"  {agreed:>2} of {len(places):<3} {100 * rate(places):3.0f}% [{100 * draws[50]:.0f}, {100 * draws[1949]:.0f}]"
        )


main()
