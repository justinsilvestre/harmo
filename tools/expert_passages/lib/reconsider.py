"""Says whether harmo hears something anew as the author does: what it ranks first before and after the moment at which
the author's new hearing is reached."""

from lib import places
from lib.passages import parse
from lib.standing import best_rank

WINDOW = 8  # Two bars, as harmo's own second judging point counts them, in quarter notes.


def judge_reconsidering(anew, harmo, score, slices):
    """Asks harmo what it ranks first at `at` before `once` is heard, and then from `once` on, a quarter note more each
    time, until the author's new hearing comes first or two bars have gone by."""
    at, once = (places.time_of(slices, anew[name]) for name in ("at", "once"))
    first, then = (parse(anew[name], None) if anew.get(name) else None for name in ("first", "then"))

    def heard(lag):
        return harmo.table_at(score, str(anew["at"]), lag)

    before, heard_past = _before(heard, slices, (at, once))
    later, table = _moved(heard, slices, (at, once), then)
    return {
        **{name: anew.get(name) for name in ("at", "first", "then", "once")},
        "before": _tops(before),
        "listened_past": heard_past,
        "held_first": first and _leads(first, before),
        "had_then": _leads(then, before),
        "after": _tops(table),
        "later": later,
        "outcome": _outcome(first and _leads(first, before), _leads(then, before), later is not None),
    }


def _before(heard, slices, times):
    """Returns the last table given before `once` begins, and whether even the earliest one has listened past that."""
    at, once = times
    last = places.slice_at(slices, once)
    first = places.slice_at(slices, at)
    for number in range(max(last - 1, first), first - 1, -1):
        table = heard(max(slices[number].start - at, 0))
        if table["given"] < last:
            return table, False
    return table, True


def _moved(heard, slices, times, then):
    """Returns how many quarter notes after `once` the new hearing comes first, or None, and the table that shows it."""
    at, once = times
    steps = {places.slice_at(slices, once + step): once + step - at for step in range(WINDOW, -1, -1)}
    table = None
    for lag in sorted(steps.values()):
        table = heard(lag)
        if _leads(then, table):
            return max(slices[table["given"]].start - once, 0), table
    return None, table


def _leads(reading, table):
    return reading is not None and best_rank(table["rows"], reading.is_said_by) == 1


def _tops(table):
    return [f"{row['figure']} in {row['key']}" for row in table["rows"] if row["rank"] == 1]


def _outcome(held_first, had_then, has_moved):
    """Names what harmo did. `held_first` is None where the author names no first hearing, so that only the move to the
    new one is judged."""
    if had_then:
        return "heard so from the start" if has_moved else "gave it up"
    if held_first is None:
        return "moved as the author" if has_moved else "did not move"
    if has_moved:
        return "moved as the author" if held_first else "came to it from another reading"
    return "kept the first" if held_first else "neither"
