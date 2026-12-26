"""Scores the judges' verdicts for plan.txt: for each kind of place, whether the judges put the reading of the better chord or the one
with the smallest sum ahead, and how often each is called wrong.

usage: python3 tools/practical/separate-questions/score.py [--places]
"""

import collections
import pathlib
import random
import sys

HERE = pathlib.Path(__file__).parent
sys.path[:0] = [str(HERE.parent / "preferred")]
import score as first_test

ORDER = ("good", "less usual", "wrong")
FIGURES = ("chord ahead", "sum ahead", "chord wrong", "sum wrong")


def shares(places):
    """Returns the share of the judgements, in percent, that each of FIGURES holds for."""
    counts, total = collections.Counter(), 0
    for place in places:
        by_group = {reading["group"]: reading["judged"] for reading in place["readings"]}
        for chord, whole in zip(by_group["chord"], by_group["sum"]):
            total += 1
            counts["chord ahead"] += ORDER.index(chord) < ORDER.index(whole)
            counts["sum ahead"] += ORDER.index(whole) < ORDER.index(chord)
            counts["chord wrong"] += chord == "wrong"
            counts["sum wrong"] += whole == "wrong"
    return {figure: 100 * counts[figure] / total for figure in FIGURES}


def main():
    first_test.HERE = HERE
    places, rng = first_test.load(), random.Random(1)
    for kind in ("clear", "plain", "open"):
        of_kind = [place for place in places if place["kind"] == kind]
        found = shares(of_kind)
        drawn = [shares(rng.choices(of_kind, k=len(of_kind))) for _ in range(2000)]
        cells = []
        for figure in FIGURES:
            low, high = (sorted(d[figure] for d in drawn)[i] for i in (50, 1949))
            cells.append(f"{figure} {found[figure]:.0f}% ({low:.0f}-{high:.0f})")
        print(f"{kind:6}{len(of_kind):3} places  " + "  ".join(cells))
    if "--places" in sys.argv:
        for place in sorted(places, key=lambda place: place["kind"]):
            print(
                f"\n{place['kind']} {place['name']} {place['piece']} m. {place['place']}: {' / '.join(place['hearings'])}"
            )
            for reading in place["readings"]:
                print(
                    f"  {reading['group']:6}{reading['label']:14}{' / '.join(reading['judged'])}: {' / '.join(reading['reasons'])}"
                )


if __name__ == "__main__":
    main()
