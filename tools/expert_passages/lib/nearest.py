"""Says what harmo ranks first where that isn't the author's reading, and how near it comes."""

import collections

KINDS = (
    "same key and chord, but for inversion or seventh",
    "same chord, another key",
    "same key, another chord",
    "neither",
)


def instead(moments, main, asks):
    """Returns the readings that share the first rank for the longest time, and how near the nearest one comes for the
    longest time. How near is None where only the key is asked, since another key is then all that it can be."""
    tops = [([row for row in rows if row["rank"] == 1], length) for rows, length in moments]
    names, kinds = collections.Counter(), collections.Counter()
    for rows, length in tops:
        names[tuple(f"{row['figure']} in {row['key']}" for row in rows)] += length
        kinds[min((_kind(row, main, asks) for row in rows), default=len(KINDS) - 1)] += length
    nearest = None if asks == "key" else KINDS[kinds.most_common(1)[0][0]]
    return {"first": list(names.most_common(1)[0][0]), "nearest": nearest}


def _kind(row, main, asks):
    """Returns the place in KINDS of one of harmo's readings, beside whichever of the author's it is nearest to."""
    if any(reading.has_chord_of(row) for reading in main):
        return 0
    if asks == "chord":
        return 3
    if any(reading.has_triad_of(row) for reading in main):
        return 1
    return 2 if any(reading.has_key_of(row) for reading in main) else 3
