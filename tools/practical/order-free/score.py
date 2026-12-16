"""Counts the judges' verdicts on the places of tools/practical/order-free/sample.json, by group and by the relation or
kind that decides each place's verdict after the change, and how often the two judges of a place agree.

usage: python3 tools/practical/order-free/score.py SAMPLE.json VERDICTS_DIR
"""

import collections
import json
import pathlib
import sys

VERDICTS = ["same", "another hearing", "less usual", "wrong", "expert questionable"]


def main():
    sample = {place["name"]: place for place in json.loads(pathlib.Path(sys.argv[1]).read_text())}
    judged = collections.defaultdict(list)
    for path in sorted(pathlib.Path(sys.argv[2]).glob("*.json")):
        for answer in json.loads(path.read_text()):
            judged[answer["name"]].append(answer["verdict"])
    by_group = collections.defaultdict(collections.Counter)
    by_reason = collections.defaultdict(collections.Counter)
    agreed = collections.Counter()
    for name, verdicts in judged.items():
        place = sample[name]
        kind, relation = place["after"][1], place["after"][2]
        reason = relation if kind in ("open", "unsourced", "equivalent") else kind
        for verdict in verdicts:
            by_group[place["group"]][verdict] += 1
            by_reason[(place["group"], reason)][verdict] += 1
        agreed[place["group"]] += len(set(verdicts)) == 1
    header = "".join(f"{v:>21}" for v in VERDICTS)
    print(f"{'group':<36}{header}{'judgements':>12}{'places agreed':>15}")
    for group, counts in by_group.items():
        places = sum(1 for name in judged if sample[name]["group"] == group)
        cells = "".join(f"{counts[v]:>21}" for v in VERDICTS)
        print(f"{group:<36}{cells}{sum(counts.values()):>12}{agreed[group]:>9} of {places}")
    print()
    for (group, reason), counts in sorted(by_reason.items()):
        cells = "".join(f"{counts[v]:>21}" for v in VERDICTS)
        print(f"  {group + ': ' + reason:<54}{cells}")


main()
