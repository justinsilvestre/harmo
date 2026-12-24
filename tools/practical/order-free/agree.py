"""Counts how well the verdicts on the places of tools/practical/order-free/sample.json agree with the judges, under
the ways of judging a reading offered: the readings of each rank judged as a reading of their own (the verdict
"before" in sample.json), every way the readings offered around it can go on (verdict scheme 5, "after"), and each
scheme given as a TSV written by the bench with the listener settings off (name, label, category, relation or kind):
scheme6.tsv judges a reading within the reading of the piece of the one hypothesis it is offered from, scheme7.tsv
within that of every hypothesis it is offered from, the best verdict counting.

A verdict agrees with a judgement where an acceptable verdict (right, written differently, defensible) meets "same"
or "another hearing", or a poor one (against a tendency, unexplained) meets "less usual" or "wrong"; "expert
questionable" is left out. Places are compared between the last scheme given and each other way.

usage: python3 tools/practical/order-free/agree.py SAMPLE.json VERDICTS_DIR SCHEME.tsv [SCHEME.tsv ...]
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


def read_scheme(path):
    now = {}
    for line in pathlib.Path(path).read_text().splitlines():
        name, label, category, kind = line.split("\t")
        now[name] = (label, category, kind)
    return now


def main():
    sample = json.loads(pathlib.Path(sys.argv[1]).read_text())
    judged = collections.defaultdict(list)
    for path in sorted(pathlib.Path(sys.argv[2]).glob("*.json")):
        for answer in json.loads(path.read_text()):
            judged[answer["name"]].append(answer["verdict"])
    schemes = [(pathlib.Path(path).stem, read_scheme(path)) for path in sys.argv[3:]]
    names = ["by rank", "scheme 5"] + [name.replace("scheme", "scheme ") for name, _ in schemes]
    last = len(names) - 1
    totals = collections.defaultdict(lambda: [0] * (len(names) + 1))
    places = collections.defaultdict(collections.Counter)
    for place in sample:
        ways = [place["before"][0], place["after"][0]]
        for _, now in schemes:
            label, category, _ = now[place["name"]]
            assert label == place["judged"], place["name"]
            ways.append(category)
        agreeing = [0] * len(ways)
        for verdict in judged[place["name"]]:
            if verdict == "expert questionable":
                continue
            totals[place["group"]][-1] += 1
            for index, way in enumerate(ways):
                agreeing[index] += agrees(way, verdict)
        for index in range(len(ways)):
            totals[place["group"]][index] += agreeing[index]
        for index in range(last):
            more = (agreeing[last] > agreeing[index]) - (agreeing[last] < agreeing[index])
            places[(place["group"], names[index])][more] += 1
            places[("all", names[index])][more] += 1
    widths = [9] + [10] * (len(names) - 1) + [6]
    print(
        f"{'kind of move (scheme 4 to 5)':<32}" + "".join(f"{n:>{w}}" for n, w in zip(names + ["of"], widths))
    )
    whole = [0] * (len(names) + 1)
    for group, counts in sorted(totals.items()):
        print(f"{group:<32}" + "".join(f"{c:>{w}}" for c, w in zip(counts, widths)))
        whole = [a + b for a, b in zip(whole, counts)]
    print(f"{'all':<32}" + "".join(f"{c:>{w}}" for c, w in zip(whole, widths)))
    print(f"\nplaces where {names[last]} agrees with more / as many / fewer judgements than")
    for (group, name), counts in sorted(places.items()):
        print(f"  {group:<32}{name:<10}{counts[1]:>4}{counts[0]:>4}{counts[-1]:>4}")


main()
