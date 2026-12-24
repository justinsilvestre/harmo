"""Counts the judges' verdicts on the places of tools/practical/true-length/sample.json, by group, and how often the two
judges of a place agree.

usage: python3 tools/practical/true-length/score.py SAMPLE.json VERDICTS_DIR
"""

import collections
import json
import pathlib
import sys

VERDICTS = ["same", "another hearing", "less usual", "wrong", "expert questionable"]


def main():
    sample = {place["name"]: place["group"] for place in json.loads(pathlib.Path(sys.argv[1]).read_text())}
    judged = collections.defaultdict(list)
    for path in sorted(pathlib.Path(sys.argv[2]).glob("*.json")):
        for answer in json.loads(path.read_text()):
            judged[answer["name"]].append(answer["verdict"])
    counts, agreed = collections.defaultdict(collections.Counter), collections.Counter()
    for name, verdicts in judged.items():
        counts[sample[name]].update(verdicts)
        agreed[sample[name]] += len(set(verdicts)) == 1
    print(f"{'group':<32}" + "".join(f"{v:>21}" for v in VERDICTS) + f"{'places agreed':>15}")
    for group, found in sorted(counts.items()):
        places = sum(1 for name in judged if sample[name] == group)
        print(
            f"{group:<32}" + "".join(f"{found[v]:>21}" for v in VERDICTS) + f"{agreed[group]:>9} of {places}"
        )


main()
