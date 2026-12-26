"""Scores the judges' verdicts for plan.txt: the shares of ../deletions/score.py, and which of the two readings listed first, before
and with the change, the judges put ahead.

usage: python3 tools/practical/chord-order/score.py [--places]
"""

import collections
import pathlib
import random
import sys

HERE = pathlib.Path(__file__).parent
sys.path[:0] = [str(HERE.parent / "preferred")]
import score as first_test

ORDER = ("good", "less usual", "wrong")


def ahead(places):
    """Returns for each place where the first reading changed its weight and, for each judge, which of the two is judged better."""
    found = []
    for place in places:
        by_group = {reading["group"]: reading for reading in place["readings"]}
        if "first-rank" in by_group and "first-rank-stops" in by_group:
            new, old = by_group["first-rank"], by_group["first-rank-stops"]
            pairs = [(ORDER.index(a), ORDER.index(b)) for a, b in zip(new["judged"], old["judged"])]
            found.append((new["weight"], ["new" if a < b else "old" if b < a else "level" for a, b in pairs]))
    return found


def shares(found):
    counts, total = collections.Counter(), 0
    for weight, judged in found:
        for which in judged:
            counts[which] += weight
            total += weight
    return {which: counts[which] / total for which in ("new", "level", "old")}


def main():
    first_test.HERE = HERE
    found = ahead(first_test.load())
    rng = random.Random(1)
    drawn = [shares(rng.choices(found, k=len(found))) for _ in range(2000)]
    print(f"Where the first reading changed ({len(found)} places), the reading judged better:")
    for which, share in shares(found).items():
        low, high = (sorted(d[which] for d in drawn)[i] for i in (50, 1949))
        print(f"  {which:6}{share:6.1%} [{low:.1%}, {high:.1%}]")
    both = collections.Counter(judged[0] if judged[0] == judged[1] else "split" for _, judged in found)
    print("  places by both judges:", dict(both))


if __name__ == "__main__":
    main()
