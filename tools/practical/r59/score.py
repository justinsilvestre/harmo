"""Scores the judges' verdicts on round 59's recovered readings.

usage: python3 tools/practical/r59/score.py SAMPLE.json VERDICTS_DIR

Prints, for the unexplained readings and for the control, the share of judge verdicts plausible, doubtful
and wrong, the places where both judges agree, the agreement between judges, the near-copy shares, and
the verdicts by kind of difference from the base's first reading (as compare-runs names it).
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
    for group in ("unexplained", "control"):
        names = [n for n in sample if sample[n]["group"] == group]
        votes = [v for n in names for v in judged[n]]
        print(f"== {group}: {len(names)} places, {len(votes)} verdicts")
        count = collections.Counter(v["verdict"] for v in votes)
        print(
            "  verdicts:", ", ".join(f"{k} {count[k]} ({100 * count[k] / len(votes):.0f}%)" for k in VERDICTS)
        )
        pairs = [tuple(v["verdict"] for v in judged[n]) for n in names if len(judged[n]) == 2]
        agree = sum(a == b for a, b in pairs)
        print(
            f"  judges agree on {agree} of {len(pairs)} places ({100 * agree / len(pairs):.0f}%);",
            "opposite (plausible against wrong):",
            sum({a, b} == {"plausible", "wrong"} for a, b in pairs),
        )
        both = collections.Counter(a for a, b in pairs if a == b)
        print("  both judges:", dict(both), "; either judge wrong:", sum("wrong" in p for p in pairs))
        dist = collections.Counter(v["distinct"] for v in votes)
        print("  distinct:", dict(dist))
        by_kind = collections.defaultdict(list)
        for n in names:
            for v in judged[n]:
                by_kind[kind(sample[n])].append(v["verdict"])
        for k, vs in sorted(by_kind.items(), key=lambda kv: -len(kv[1])):
            c = collections.Counter(vs)
            print(f"   {k:40} n={len(vs):3}  " + " ".join(f"{x[0]}{c[x]}" for x in VERDICTS))


def kind(place):
    """How the reading judged differs from the nearest expert label: key, root, inversion or quality."""
    key, chord = place["reading"].split(": ", 1)
    best = None
    for expert in place["experts"]:
        ekey, echord = expert.split(": ", 1)
        same_key = ekey == key
        r, e = root(chord), root(echord)
        if r == e:
            what = "same numeral, other figure/quality" if chord != echord else "same label"
        else:
            what = "other numeral"
        label = ("same key, " if same_key else "other key, ") + what
        if best is None or (same_key and r == e):
            best = label
    return best


def root(chord):
    numeral = chord.split("/")[0]
    return "".join(c for c in numeral if c.upper() in "IV").upper() or numeral[:3]


main()
