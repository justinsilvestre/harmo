"""Scores the judges' verdicts on the chords that round 66's trial adds to those offered by layer.

usage: python3 tools/practical/r66/score.py SAMPLE.json VERDICTS_DIR

Prints the judge verdicts plausible, doubtful and wrong over all places, by the figure added (a triad's second
inversion or another), and by the bench's verdict, with the places where the two judges agree, then the places that
either judge called wrong, with their reasons.
"""

import collections
import json
import pathlib
import sys

VERDICTS = ("plausible", "doubtful", "wrong")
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


def is_triad_six_four(chord):
    parts = chord.split()
    return len(parts) == 3 and parts[2] == "64"


def main():
    sample = {p["name"]: p for p in json.loads(pathlib.Path(sys.argv[1]).read_text())}
    judged = collections.defaultdict(list)
    for path in sorted(pathlib.Path(sys.argv[2]).glob("*.json")):
        for v in json.loads(path.read_text()):
            judged[v["name"]].append(v)
    tally("all", list(sample), judged)
    tally(
        "a triad's second inversion", [n for n, p in sample.items() if is_triad_six_four(p["judged"])], judged
    )
    tally("any other figure", [n for n, p in sample.items() if not is_triad_six_four(p["judged"])], judged)
    for bench in BENCH:
        tally(f"bench {bench}", [n for n, p in sample.items() if p["verdict"] == bench], judged)
    print("\nplaces either judge called wrong:")
    for n, p in sorted(sample.items()):
        if any(v["verdict"] == "wrong" for v in judged[n]):
            verdicts = "/".join(v["verdict"][0] for v in judged[n])
            print(
                f"  {n} bench {p['verdict']:12} {verdicts}  {p['piece']} m{p['place'].split('.')[0]}"
                f"  {p['judged']} against {' | '.join(p.get('experts', [p.get('first', '')]))}"
            )
            for v in judged[n]:
                print(f"      - {v['reason']}")


main()
