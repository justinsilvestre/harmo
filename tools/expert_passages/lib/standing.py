"""Where a reading stands among those that harmo considered: ranked first, offered lower, or not offered and why."""

import collections

FIRST, LOWER, ABSENT, NAMELESS = "first", "lower", "not offered", "no name"
STATUSES = (FIRST, LOWER, ABSENT, NAMELESS)
NEVER = {"step": "Suggested", "rule": None, "short": "nothing suggested it"}
UNWRITABLE = {"status": NAMELESS, "first": 0, "offered": 0}


def best_rank(rows, says):
    """Returns the best rank among the rows that say something, or None where none of them is offered."""
    return min((row["rank"] for row in rows if row["rank"] is not None and says(row)), default=None)


def stop_of(rows, says):
    """Returns what stopped the row that went furthest of those that say something."""
    stops = [(len(row["reasons"]), row["reasons"][-1]) for row in rows if says(row) and row["reasons"]]
    if not stops:
        return NEVER
    last = max(stops, key=lambda stop: stop[0])[1]
    return {name: last[name] for name in ("step", "rule", "short")}


def standing(moments, says):
    """Sums up where a reading stands over some moments, given as (rows, quarter notes), by share of the time."""
    total = sum(length for _, length in moments)
    ranks, stops = collections.Counter(), collections.Counter()
    shared = 0
    for rows, length in moments:
        rank = best_rank(rows, says)
        ranks[rank] += length / total
        shared += length / total if rank == 1 and _is_shared(rows, says) else 0
        if rank is None:
            stops[tuple(stop_of(rows, says).values())] += length / total
    offered = sum(share for rank, share in ranks.items() if rank is not None)
    found = {"status": _status(ranks[1], offered), "first": round(ranks[1], 3), "offered": round(offered, 3)}
    if found["status"] == FIRST:
        found["shared"] = shared > ranks[1] / 2
    if offered:
        found["rank"] = max(
            (rank for rank in ranks if rank is not None), key=lambda rank: (ranks[rank], -rank)
        )
    if found["status"] == ABSENT:
        found["stopped"] = dict(zip(NEVER, stops.most_common(1)[0][0], strict=True))
    return found


def _is_shared(rows, says):
    """Returns whether a reading that doesn't say the same stands in the first rank too."""
    return any(row["rank"] == 1 and not says(row) for row in rows)


def _status(first, offered):
    """A reading has a status where it has it for more than half of the time."""
    return FIRST if first > 0.5 else LOWER if offered > 0.5 else ABSENT


def share_above(moments, says, author_says):
    """Returns the share of the time over which a reading is offered above the author's, or without it."""
    total = sum(length for _, length in moments)
    return round(sum(length for rows, length in moments if _is_above(rows, says, author_says)) / total, 3)


def _is_above(rows, says, author_says):
    rank, author = best_rank(rows, says), best_rank(rows, author_says)
    return rank is not None and (author is None or rank < author)
