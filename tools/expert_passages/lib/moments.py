"""Judges one moment of a passage: where the author's reading stands, and those beside it."""

from lib import beneath, grounds, keys_beneath, nearest, places
from lib import passages as written
from lib.standing import FIRST, NAMELESS, UNWRITABLE, best_rank, share_above, standing


def judge_moment(moment, slices, tables, refused):
    """Returns what became of a moment's readings. `tables` holds harmo's by when they are read: `end`, with the whole
    piece heard, and `two_bars`. `refused` names the readings that harmo cannot write."""
    span = span_of(moment, slices)
    main = [written.parse(text, moment["asks"]) for text in written.main_accepts(moment)]
    found = {name: _stand(moment, main, _rows(table, span), refused) for name, table in tables.items()}
    kept = {name: moment.get(name) for name in ("at", "to", "asks", "stated", "decorates")}
    judged = {
        **kept,
        "at": str(kept["at"]),
        "sure": moment.get("sure", True),
        "author": written.main_accepts(moment),
        "beneath": beneath.judge_beneath(
            moment, [(tables["end"][number]["beneath"], length) for number, length in span]
        ),
        "key_beneath": keys_beneath.judge_key_beneath(
            moment, [(tables["end"][number].get("keys_beneath"), length) for number, length in span]
        ),
    }
    at_end = _rows(tables["end"], span)
    if found["end"]["author"]["status"] == FIRST:
        return {**judged, **found, "reasons": _reasons(moment, main, slices, at_end)}
    return {**judged, **found, "reasons": [], "instead": nearest.instead(at_end, main, moment["asks"])}


def span_of(moment, slices):
    """Returns the (slice, quarter notes) over which a moment's reading holds."""
    end = None if moment.get("to") is None else places.end_of_reading(slices, moment["to"])
    return places.slices_between(slices, places.time_of(slices, moment["at"]), end)


def _rows(table, span):
    return [(table[number]["rows"], length) for number, length in span]


def _says(texts, asks):
    parsed = [written.parse(text, asks) for text in texts]
    return lambda row: any(reading.is_said_by(row) for reading in parsed)


def _stand(moment, main, moments, refused):
    def author_says(row):
        return any(reading.is_said_by(row) for reading in main)

    author = _stand_of(main, moments, refused)
    if author["status"] == NAMELESS and any(reading.notes for reading in main):
        author["by notes"] = standing(moments, lambda row: any(reading.has_notes_of(row) for reading in main))
    against = moment.get("argued_against") or []
    return {
        "author": author,
        "others": [
            {**accept, **_stand_of([written.parse(accept["reading"], moment["asks"])], moments, refused)}
            for accept in written.other_accepts(moment)
        ],
        "argued": [
            {
                "reading": text,
                **_stand_of([written.parse(text, moment["asks"])], moments, refused),
                "above": share_above(moments, _says([text], moment["asks"]), author_says),
            }
            for text in against
        ],
        **_alone(moment["asks"], main, moments),
    }


def _stand_of(readings, moments, refused):
    """Returns where any of some readings stands, or that harmo has a name for none of them."""
    if not any(is_nameable(reading, refused) for reading in readings):
        return UNWRITABLE.copy()
    return standing(moments, lambda row: any(reading.is_said_by(row) for reading in readings))


def is_nameable(reading, refused):
    return reading.is_named and reading.name() not in refused


def _alone(asks, main, moments):
    """Returns where the author's chord stands, whatever its inversion and seventh, and where their key stands."""
    found = {}
    if asks != "key":
        found["chord"] = standing(moments, lambda row: any(reading.has_chord_of(row) for reading in main))
    if asks == "reading":
        found["key"] = standing(moments, lambda row: any(reading.has_key_of(row) for reading in main))
    return found


def _reasons(moment, main, slices, moments):
    """Judges the author's reasons where their reading first comes first."""

    def author_says(row):
        return any(reading.is_said_by(row) for reading in main)

    rows = next(rows for rows, _ in moments if best_rank(rows, author_says) == 1)
    argued = _says(moment.get("argued_against") or [], moment["asks"])
    return [
        grounds.judge_reason(reason, (rows, author_says, argued), slices)
        for reason in moment.get("reasons") or []
    ]
