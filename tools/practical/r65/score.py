"""Scores the judges' verdicts on the keys and chords that the offer rules restored in round 65 add to those offered
by layer.

usage: python3 tools/practical/r65/score.py SAMPLE.json VERDICTS_DIR

Prints, for each group of the draw and for each of the bench's verdicts, the judge verdicts plausible, doubtful and
wrong, the places where the two judges agree, and the places that either judge called wrong, with their reasons.
"""

import collections
import json
import pathlib
import sys

VERDICTS = ("plausible", "doubtful", "wrong")
GROUPS = (
    "parallel_minor",
    "parallel_major",
    "near_before",
    "near_since",
    "pivot_before",
    "pivot_since",
    "figure",
)
BENCH = ("right", "written differently", "defensible", "unexplained")


def tally(title, names, judged):
    votes = [v["verdict"] for n in names for v in judged[n]]
    if not votes:
        return
    count = collections.Counter(votes)
    pairs = [tuple(v["verdict"] for v in judged[n]) for n in names if len(judged[n]) == 2]
    agree = sum(a == b for a, b in pairs)
    print(
        f"{title:36} places {len(names):2}  "
        + "  ".join(f"{k} {count[k]:2}" for k in VERDICTS)
        + f"  agree {agree}/{len(pairs)}"
    )


def main():
    sample = {p["name"]: p for p in json.loads(pathlib.Path(sys.argv[1]).read_text())}
    judged = collections.defaultdict(list)
    for path in sorted(pathlib.Path(sys.argv[2]).glob("*.json")):
        for v in json.loads(path.read_text()):
            judged[v["name"]].append(v)
    tally("all", list(sample), judged)
    for group in GROUPS:
        tally(f"group {group}", [n for n, p in sample.items() if p["group"] == group], judged)
        for bench in BENCH:
            names = [n for n, p in sample.items() if p["group"] == group and p["verdict"] == bench]
            tally(f"  bench {bench}", names, judged)
    for bench in BENCH:
        tally(f"bench {bench}", [n for n, p in sample.items() if p["verdict"] == bench], judged)
    print("\nplaces either judge called wrong:")
    for n, p in sorted(sample.items()):
        if any(v["verdict"] == "wrong" for v in judged[n]):
            verdicts = "/".join(v["verdict"][0] for v in judged[n])
            print(
                f"  {n} {p['group']:14} bench {p['verdict']:12} {verdicts}  {p['piece']} m{p['place'].split('.')[0]}"
                f"  {p['judged']} against {' | '.join(p['experts'])}"
            )
            for v in judged[n]:
                print(f"      - {v['reason']}")


main()
