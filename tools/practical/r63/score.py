"""Scores the judges' verdicts on the keys that round 63's three rules add to the keys offered by layer.

usage: python3 tools/practical/r63/score.py SAMPLE.json VERDICTS_DIR

Prints, for each rule and for each of the bench's verdicts on the key, the judge verdicts plausible, doubtful and
wrong, the places where the two judges agree, and the places that either judge called wrong.
"""

import collections
import json
import pathlib
import sys

VERDICTS = ("plausible", "doubtful", "wrong")


def main():
    sample = {p["name"]: p for p in json.loads(pathlib.Path(sys.argv[1]).read_text())}
    judged = collections.defaultdict(list)
    for path in sorted(pathlib.Path(sys.argv[2]).glob("*.json")):
        for v in json.loads(path.read_text()):
            judged[v["name"]].append(v)
    groups = [("all", lambda p: True)]
    groups += [(f"rule {r}", lambda p, r=r: p["rule"] == r) for r in ("parallel", "held_near", "tonicized")]
    groups += [
        (f"bench {b}", lambda p, b=b: p["verdict"] == b)
        for b in ("right", "written differently", "defensible", "unexplained")
    ]
    groups += [
        (f"{r}, defensible", lambda p, r=r: p["rule"] == r and p["verdict"] == "defensible")
        for r in ("parallel", "held_near", "tonicized")
    ]
    for title, keep in groups:
        names = [n for n in sample if keep(sample[n])]
        votes = [v["verdict"] for n in names for v in judged[n]]
        if not votes:
            continue
        count = collections.Counter(votes)
        pairs = [tuple(v["verdict"] for v in judged[n]) for n in names if len(judged[n]) == 2]
        agree = sum(a == b for a, b in pairs)
        good, wrong = count["plausible"], count["wrong"]
        ratio = f"{good / wrong:.1f}" if wrong else "inf"
        print(
            f"{title:32} places {len(names):2}  "
            + "  ".join(f"{k} {count[k]:2} ({100 * count[k] / len(votes):3.0f}%)" for k in VERDICTS)
            + f"  plausible:wrong {ratio}  agree {agree}/{len(pairs)}, opposite {sum({a, b} == {'plausible', 'wrong'} for a, b in pairs)}"
        )
    print("\nplaces either judge called wrong:")
    for n, p in sorted(sample.items()):
        if any(v["verdict"] == "wrong" for v in judged[n]):
            verdicts = "/".join(v["verdict"][0] for v in judged[n])
            print(
                f"  {n} {p['rule']:9} bench {p['verdict']:12} {verdicts}  {p['piece']} m{p['place'].split('.')[0]}"
                f"  key {p['key']} against {' | '.join(p['experts'])}"
            )
            for v in judged[n]:
                print(f"      - {v['reason']}")


main()
