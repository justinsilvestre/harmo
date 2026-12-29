"""Writes the pages from which a reader judges whether harmo reaches a reading for the author's reasons."""

import random
import re

from lib import conventions, places
from lib import passages as written
from lib.moments import span_of
from lib.standing import FIRST, best_rank

ANSWERS = ("same", "partly", "other")
READING = re.compile(
    r"([b#♭♯]*(?:It|Fr|Ger|[ivIV]+)[°oø+⁺]?[⁰¹²³⁴⁵⁶⁷⁸⁹₀-₉\d]*(?:/[b#♭♯]*[ivIV]+[°o]?)?) in ([A-Ga-g][b#♭♯]*)(?: (major|minor))?"
)
AROUND = 8  # Quarter notes of music shown before and after the moment.


def moments_reached(run):
    """Returns (passage result, moment result) for every moment at which the author's reading comes first."""
    return [
        (passage, moment)
        for passage in run["passages"]
        for moment in passage.get("moments", [])
        if moment["end"]["author"]["status"] == FIRST
    ]


def draw(found, count, seed):
    """Draws some of the moments, or keeps all, in the order in which they stand."""
    if count is None or count >= len(found):
        return found
    chosen = sorted(random.Random(seed).sample(range(len(found)), count))
    return [found[number] for number in chosen]


def leads(moment, rows):
    """Returns whether the author's reading comes first among some rows."""
    main = [written.parse(text, moment["asks"]) for text in written.main_accepts(moment)]
    return best_rank(rows, lambda row: any(reading.is_said_by(row) for reading in main)) == 1


def own_and_rival(moment, rows):
    """Returns the names of the reading that harmo ranks first for the author and of its nearest rival: what the author
    argues against, where that is offered, or else the next reading offered."""
    main = [written.parse(text, moment["asks"]) for text in written.main_accepts(moment)]
    argued = [written.parse(text, moment["asks"]) for text in moment.get("argued_against") or []]
    offered = sorted((row for row in rows if row["rank"] is not None), key=lambda row: row["rank"])
    own = [row for row in offered if any(reading.is_said_by(row) for reading in main)]
    others = [row for row in offered if row not in own]
    named = [row for row in others if any(reading.is_said_by(row) for reading in argued)]
    return [f"{row['figure']} in {row['key']}" for row in [*own[:1], *(named or others)[:1]]]


def cut(explanation, names):
    """Leaves out of an explanation the lines that name only other readings than those given."""
    wanted = set(names)
    kept, is_dropped = [], False
    for line in explanation.splitlines():
        if line.startswith("Sources: "):
            continue
        if line.startswith("Reading: "):
            is_dropped = not (named_in(line) & wanted)
        elif line.isupper():
            is_dropped = False
        named = named_in(line)
        if not is_dropped and (not named or named & wanted):
            kept.append(line)
    return "\n".join(kept)


def named_in(line):
    """Returns the readings that a line names, in harmo's plain notation."""
    return {_plain(*found) for found in READING.findall(line)}


def _plain(figure, key, mode):
    key = conventions.plain_key(f"{key} {mode}" if mode else key)
    try:
        return f"{conventions.plain_figure(figure, is_minor=key[0].islower())} in {key}"
    except ValueError:
        return f"{figure} in {key}"


def notes_around(moment, slices):
    """Returns the lines of the notes from two bars before a moment to two bars after, the moment's own marked."""
    span = [number for number, _ in span_of(moment, slices)]
    start, end = slices[span[0]].start - AROUND, slices[span[-1]].start + AROUND
    near = [
        number
        for number, piece in enumerate(slices)
        if start - places.NEAR <= piece.start <= end + places.NEAR
    ]
    return "\n".join(("> " if number in span else "  ") + _short(slices[number]) for number in near)


def _short(piece):
    return f"m. {piece.measure} beat {piece.beat:g}, lasts {piece.length:g}: {piece.notes or 'rest'}"


def page(name, passage, moment, parts):
    """Returns a page. `parts` holds the notes, the two readings compared and the explanation, already cut."""
    notes, names, explanation = parts
    reasons = [
        f"- {reason['says'] or reason['kind']} ({reason['kind']})" for reason in moment.get("reasons") or []
    ]
    rival = f" Its nearest rival: {names[1]}." if len(names) > 1 else ""
    held = f"{moment['at']}" + (f" to {moment['to']}" if moment.get("to") else "")
    return "\n".join([
        f"# {name}: {passage['piece']}, {held}",
        "",
        f"The author's reading: **{' or '.join(written.main_accepts(moment))}**.{rival}",
        "",
        "## The author's reasons",
        str(passage.get("account") or "").strip(),
        *reasons,
        "",
        "## The notes (marked > where the reading holds, * where a note is struck)",
        "```",
        notes,
        "```",
        "## What harmo says",
        "```",
        explanation,
        "```",
        "",
    ])  # fmt: skip


QUESTION = """\
# For each page: does harmo reach the author's reading for the same reason?
#   same     what decides for harmo is what decides for the author
#   partly   some of the author's reasons are there, or the same reason beside others that weigh more
#   other    harmo gets there by other reasons
# Judge the reasons, not the reading, which is the author's in every case.
"""


def blank_answers(entries):
    """Returns the file in which the reader answers, one entry for each page."""
    lines = [
        f'- {{page: {name}, id: "{id}", at: "{at}", asks: {asks}, answer: null, why: null}}'
        for name, id, at, asks in entries
    ]
    return QUESTION + "\n".join(lines) + "\n"


def with_answers(run, answers):
    """Returns the run with the answers beside the moments that they judge, or raises ValueError at a wrong one."""
    given = {
        (str(entry["id"]), str(entry["at"]), entry["asks"]): entry["answer"]
        for entry in answers
        if entry["answer"] is not None
    }
    wrong = sorted({str(answer) for answer in given.values()} - set(ANSWERS))
    known = {(passage["id"], moment["at"], moment["asks"]) for passage, moment in moments_reached(run)}
    if wrong or given.keys() - known:
        raise ValueError(f"answers that can't be read: {wrong or sorted(given.keys() - known)}")
    passages = [
        {**passage, "moments": [_judged(passage, moment, given) for moment in passage["moments"]]}
        if "moments" in passage
        else passage
        for passage in run["passages"]
    ]
    return {**run, "passages": passages}


def _judged(passage, moment, given):
    answer = given.get((passage["id"], moment["at"], moment["asks"]))
    return {**moment, "judged": answer} if answer else moment
