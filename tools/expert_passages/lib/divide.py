"""Divides the passages into an open part and one kept aside, by piece and evenly over authors and kinds."""

import collections
import random

TRIES = 40


def pieces_together(items, is_same):
    """Groups items of which any two are on one piece, however many steps lead from one to the other."""
    groups = []
    for item in items:
        touched = [group for group in groups if any(is_same(item, other) for other in group)]
        groups = [group for group in groups if group not in touched]
        groups.append([item, *(other for group in touched for other in group)])
    return groups


def draw_half(groups, traits_of, seed):
    """Returns the numbers of the groups that make up half of the items, with half of the items of each trait as nearly as
    a search from several random starts finds. `traits_of` gives the authors and kinds of an item."""
    counts = [
        collections.Counter(trait for item in group for trait in ("", *traits_of(item))) for group in groups
    ]
    rng = random.Random(seed)
    drawn = (
        _improve({n for n in range(len(groups)) if rng.random() < 0.5}, counts, rng) for _ in range(TRIES)
    )
    return min(drawn, key=lambda chosen: (_unevenness(chosen, counts), sorted(chosen)), default=set())


def _improve(chosen, counts, rng):
    """Moves one group at a time, or swaps two, as long as that makes the halves more even."""
    best = _unevenness(chosen, counts)
    is_better = True
    while is_better:
        is_better = False
        for changed in _changes(len(counts), rng):
            found = _unevenness(chosen ^ changed, counts)
            if found < best:
                chosen, best, is_better = chosen ^ changed, found, True
    return chosen


def _changes(count, rng):
    changes = [{number} for number in range(count)]
    changes += [{rng.randrange(count), rng.randrange(count)} for _ in range(3 * count)]
    rng.shuffle(changes)
    return changes


def _unevenness(chosen, counts):
    """Sums the squares of what each trait has too many on one side, the whole number of items counting most."""
    balance = collections.Counter()
    for number, traits in enumerate(counts):
        for trait, count in traits.items():
            balance[trait] += count if number in chosen else -count
    return sum((10 if trait == "" else 1) * value * value for trait, value in balance.items())
