"""Scores the judges' verdicts on where a tonicized key ends, as plan.txt fixes it.

usage: python3 tools/practical/key-end/score.py [--places]

It reads sample.json, key-1.json, key-2.json and verdicts/ beside it. `--places` lists the readings judged with their verdicts.
Shares are of the judgements, each reading weighted by the music it stands for; intervals are 95%, from drawing the places again
2000 times.
"""

import pathlib
import random
import sys

HERE = pathlib.Path(__file__).parent
sys.path[:0] = [str(HERE.parent / "preferred")]
import score as first_test

GROUPS = {"ranked first": "first", "becomes": "becomes", "only without": "without", "possible": "possible"}


def main():
    first_test.HERE = HERE
    places = first_test.load()
    first_test.SETS = {name: (group,) for name, group in GROUPS.items()}
    rng, rows = random.Random(1), first_test.tallies(places)
    found = first_test.shares(rows)
    drawn = [first_test.shares(rng.choices(rows, k=len(rows))) for _ in range(2000)]
    readings = [(place, reading) for place in places for reading in place["readings"]]
    print(f"{len(places)} places\n{'':16}readings  {'wrong':>19}  {'good':>19}")
    for name, group in GROUPS.items():
        cells = []
        for i in (0, 1):
            values = [d[name][i] for d in drawn if d[name][i] == d[name][i]]
            cells.append(first_test.told(found[name][i], values))
        count = sum(reading["group"] == group for _, reading in readings)
        print(f"{name:16}{count:8}  {cells[0]:>19}  {cells[1]:>19}")
    gaps = [d["becomes"][0] - d["only without"][0] for d in drawn]
    gap = found["becomes"][0] - found["only without"][0]
    print(f"\nbecomes - only without, wrong: {first_test.told(gap, gaps)}")
    first_test.trust([place | {"experts": []} for place in places])
    if "--places" in sys.argv:
        for place, reading in sorted(readings, key=lambda entry: entry[1]["group"]):
            if reading["group"] in ("becomes", "without"):
                print(
                    f"{reading['group']:8}{place['name']} {place['piece']} q{place['time']} {reading['label']}"
                    f" | {' / '.join(reading['judged'])} | {' / '.join(reading['reasons'])}"
                )


if __name__ == "__main__":
    main()
