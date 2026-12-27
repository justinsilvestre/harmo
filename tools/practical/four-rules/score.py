"""Scores the judges' verdicts on what each of four rules leaves out, as plan.txt fixes it.

usage: python3 tools/practical/four-rules/score.py [--places]

It reads sample.json, key-1.json, key-2.json and verdicts/ beside it. Shares are of the judgements, each reading weighted by the
music it stands for; intervals are 95%, from drawing the places again 2000 times. What the engine ranks first or offers as only
possible is weighted by the places of each rule, and given for each rule by itself. `--places` lists the readings judged.
"""

import math
import pathlib
import random
import sys

HERE = pathlib.Path(__file__).parent
sys.path[:0] = [str(HERE.parent / "preferred")]
import score as first_test

RULES = ("under", "accent", "diatonic", "mode")


def main():
    first_test.HERE = HERE
    places = first_test.load()
    for rule in RULES:
        of_rule = [place for place in places if place["rule"] == rule]
        groups = (rule, f"{rule}-stops", f"{rule}-added", "first", "possible")
        first_test.SETS = {name: (name,) for name in groups}
        rng, rows = random.Random(1), first_test.tallies(of_rule)
        found = first_test.shares(rows)
        drawn = [first_test.shares(rng.choices(rows, k=len(rows))) for _ in range(2000)]

        def told(value, values):
            held = [v for v in values if not math.isnan(v)]
            return first_test.told(value, held) if held else "none"

        print(f"\n{rule}: {len(of_rule)} places\n{'':16}readings  {'wrong':>21}  {'good':>21}")
        for name in groups:
            cells = [told(found[name][i], [d[name][i] for d in drawn]) for i in (0, 1)]
            count = sum(reading["group"] == name for place in of_rule for reading in place["readings"])
            print(f"{name:16}{count:8}  {cells[0]:>21}  {cells[1]:>21}")
        for name, other in ((rule, f"{rule}-stops"), (f"{rule}-added", "possible")):
            gaps = [d[name][0] - d[other][0] for d in drawn]
            print(f"wrong, {name} less {other}: {told(found[name][0] - found[other][0], gaps)}")
    first_test.trust([place | {"experts": []} for place in places])
    if "--places" in sys.argv:
        listed = [(reading["group"], place, reading) for place in places for reading in place["readings"]]
        for group, place, reading in sorted(listed, key=lambda entry: (entry[1]["rule"], entry[0])):
            if group not in ("first", "possible"):
                print(
                    f"{group:15}{place['name']} {place['piece']} q{place['time']} {reading['label']} ({reading['verdict']})"
                    f" | {' / '.join(reading['judged'])} | {' / '.join(reading['reasons'])}"
                )


if __name__ == "__main__":
    main()
