"""Counts how well the verdicts on the places of tools/practical/order-free/sample.json agree with the judges, under
three ways of judging a reading offered: the readings of each rank judged as a reading of their own (the verdict
"before" in sample.json), every way the readings offered around it can go on (verdict scheme 5, "after"), and the
reading of the piece it is offered from (scheme 6, scheme6.tsv: name, label, category, relation or kind, written by
the bench of scheme 6 with the listener settings off).

A verdict agrees with a judgement where an acceptable verdict (right, written differently, defensible) meets "same"
or "another hearing", or a poor one (against a tendency, unexplained) meets "less usual" or "wrong"; "expert
questionable" is left out.

usage: python3 tools/practical/order-free/agree.py SAMPLE.json VERDICTS_DIR SCHEME6.tsv
"""

import collections
import json
import pathlib
import sys

ACCEPTABLE = {"right", "written differently", "defensible"}


def agrees(category, verdict):
    if verdict == "expert questionable":
        return None
    return (category in ACCEPTABLE) == (verdict in ("same", "another hearing"))


def main():
    sample = json.loads(pathlib.Path(sys.argv[1]).read_text())
    judged = collections.defaultdict(list)
    for path in sorted(pathlib.Path(sys.argv[2]).glob("*.json")):
        for answer in json.loads(path.read_text()):
            judged[answer["name"]].append(answer["verdict"])
    now = {}
    for line in pathlib.Path(sys.argv[3]).read_text().splitlines():
        name, label, category, kind = line.split("\t")
        now[name] = (label, category, kind)
    totals = collections.defaultdict(lambda: [0, 0, 0, 0])
    places = collections.defaultdict(collections.Counter)
    for place in sample:
        label, category, _ = now[place["name"]]
        assert label == place["judged"], place["name"]
        ways = [place["before"][0], place["after"][0], category]
        agreeing = [0, 0, 0]
        for verdict in judged[place["name"]]:
            if verdict == "expert questionable":
                continue
            totals[place["group"]][3] += 1
            for index, way in enumerate(ways):
                agreeing[index] += agrees(way, verdict)
        for index in range(3):
            totals[place["group"]][index] += agreeing[index]
        for name, index in (("scheme 5", 1), ("by rank", 0)):
            more = (agreeing[2] > agreeing[index]) - (agreeing[2] < agreeing[index])
            places[(place["group"], name)][more] += 1
            places[("all", name)][more] += 1
    print(f"{'kind of move (scheme 4 to 5)':<32}{'by rank':>9}{'scheme 5':>10}{'scheme 6':>10}{'of':>6}")
    whole = [0, 0, 0, 0]
    for group, counts in sorted(totals.items()):
        print(f"{group:<32}" + "".join(f"{c:>{w}}" for c, w in zip(counts, (9, 10, 10, 6))))
        whole = [a + b for a, b in zip(whole, counts)]
    print(f"{'all':<32}" + "".join(f"{c:>{w}}" for c, w in zip(whole, (9, 10, 10, 6))))
    print("\nplaces where scheme 6 agrees with more / as many / fewer judgements than")
    for (group, name), counts in sorted(places.items()):
        print(f"  {group:<32}{name:<10}{counts[1]:>4}{counts[0]:>4}{counts[-1]:>4}")


main()
