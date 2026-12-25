"""Scores the judges' verdicts on the readings that become or stop being preferred once rules are deleted, as plan.txt fixes it.

usage: python3 tools/practical/deletions/score.py [--places]

It reads sample.json, key-1.json, key-2.json and verdicts/ beside it. `--places` lists the readings judged with their verdicts.
Shares are of the judgements, each reading weighted by the music it stands for; intervals are 95%, from drawing the places again
2000 times.
"""

import math
import pathlib
import random
import sys

HERE = pathlib.Path(__file__).parent
sys.path[:0] = [str(HERE.parent / "preferred")]
import score as first_test

HALFWAY = 0.44  # between the readings ranked first and the possible ones of the first test (../preferred)
FIXED = ("first", "possible")
STOPS = "-stops"


def main():
    first_test.HERE = HERE
    first_test.SETS = {}
    places = first_test.load()
    readings = [(place, reading) for place in places for reading in place["readings"]]
    groups = list(dict.fromkeys(reading["group"] for _, reading in readings))
    runs = sorted(group for group in groups if group not in FIXED and not group.endswith(STOPS))
    first_test.SETS = {name: (name,) for name in (*FIXED, *(n for run in runs for n in (run, run + STOPS)))}
    rng, rows = random.Random(1), first_test.tallies(places)
    found = first_test.shares(rows)
    drawn = [first_test.shares(rng.choices(rows, k=len(rows))) for _ in range(2000)]

    def told(value, values):
        held = [v for v in values if not math.isnan(v)]
        return first_test.told(value, held) if held else "none"

    print(f"{len(places)} places\n{'':16}readings  {'wrong':>19}  {'good':>19}")
    for name in first_test.SETS:
        cells = [told(found[name][i], [d[name][i] for d in drawn]) for i in (0, 1)]
        count = sum(reading["group"] == name for _, reading in readings)
        holds = "" if name not in runs else "  below" if found[name][0] < HALFWAY else "  NOT below"
        print(f"{name:16}{count:8}  {cells[0]:>19}  {cells[1]:>19}{holds}{' halfway' if holds else ''}")
    print("\nBecomes - stops, wrong")
    for run in runs:
        gaps = [d[run][0] - d[run + STOPS][0] for d in drawn]
        print(f"{run:16}{told(found[run][0] - found[run + STOPS][0], gaps)}")
    first_test.trust([place | {"experts": []} for place in places])
    if "--places" in sys.argv:
        for place, reading in sorted(readings, key=lambda entry: entry[1]["group"]):
            if reading["group"] not in ("first", "possible"):
                print(
                    f"{reading['group']:13}{place['name']} {place['piece']} q{place['time']} {reading['label']}"
                    f" | {' / '.join(reading['judged'])} | {' / '.join(reading['reasons'])}"
                )


if __name__ == "__main__":
    main()
