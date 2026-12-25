"""Scores the judges' verdicts on the two reasons narrowed in the rule for preferred readings, as plan.txt fixes it.

usage: python3 tools/practical/preferred/built/score.py [--places]

It reads sample.json, key-1.json, key-2.json and verdicts/ beside it. `--places` lists every reading of the four groups with its
verdicts. Shares are of the judgements, each reading weighted by the music it stands for; intervals are 95%, from drawing the
places again 2000 times.
"""

import pathlib
import random
import sys

HERE = pathlib.Path(__file__).parent
sys.path[:0] = [str(HERE.parent)]
import score as first_test

HALFWAY = 0.44  # between the readings ranked first and the possible ones of the first test
REASONS = {"strong beat": ("strong in", "strong out"), "open question": ("seventh in", "question out")}
SETS = {
    "ranked first": ("first",),
    "strong in": ("strong in",),
    "strong out": ("strong out",),
    "seventh in": ("seventh in",),
    "question out": ("question out",),
    "possible": ("possible",),
}


def question_of(reading, first):
    """Names what a reading taken out of the open questions differs in from the reading ranked first."""
    if reading["root"] == first["root"] and reading["quality"] == first["quality"]:
        return "another bass"
    if reading["root"] == first["root"]:
        return "a seventh added" if "Seventh" in reading["quality"] else "a seventh left out"
    if first["quality"] == "DominantSeventh" and reading["root"] == (first["root"] + 4) % 12:
        return "vii° for V7"
    return "beside another preferred reading"


def main():
    first_test.HERE, first_test.SETS = HERE, SETS
    places = first_test.load()
    rng, rows = random.Random(1), first_test.tallies(places)
    found = first_test.shares(rows)
    drawn = [first_test.shares(rng.choices(rows, k=len(rows))) for _ in range(2000)]
    readings = [(place, reading) for place in places for reading in place["readings"]]
    print(f"{len(places)} places\n{'':16}readings  {'wrong':>19}  {'good':>19}")
    for name in SETS:
        cells = [first_test.told(found[name][i], [d[name][i] for d in drawn]) for i in (0, 1)]
        count = sum(reading["group"] == name for _, reading in readings)
        print(f"{name:16}{count or len(places):8}  {cells[0]:>19}  {cells[1]:>19}")
    for name, (kept, out) in REASONS.items():
        gaps = [d[out][0] - d[kept][0] for d in drawn]
        gap = found[out][0] - found[kept][0]
        holds = [
            first_test.interval(gaps)[0] > 0,
            found[kept][0] < HALFWAY,
            found[out][0] >= HALFWAY,
        ]
        print(f"\n{name}: taken out - kept, wrong {first_test.told(gap, gaps)}")
        print(f"  more often wrong: {holds[0]}; kept below halfway: {holds[1]}; out above it: {holds[2]}")
    print("\nWhat was taken out of the open questions, not weighted")
    kinds = {}
    for place, reading in readings:
        if reading["group"] == "question out":
            first = next(r for r in place["readings"] if r["group"] == "first")
            kinds.setdefault(question_of(reading, first), []).extend(reading["judged"])
    for kind, judged in sorted(kinds.items()):
        shares = ", ".join(f"{judged.count(v)} {v}" for v in ("good", "less usual", "wrong"))
        print(f"  {kind:34}{len(judged) // 2:3} readings: {shares}")
    first_test.trust(places)
    if "--places" in sys.argv:
        for place, reading in sorted(readings, key=lambda entry: entry[1]["group"]):
            if reading["group"] not in ("first", "possible"):
                print(
                    f"{reading['group']:13}{place['name']} {place['piece']} {place['place']} {reading['label']}"
                    f" | {' / '.join(reading['judged'])} | {' / '.join(reading['reasons'])}"
                )


if __name__ == "__main__":
    main()
