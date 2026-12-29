"""The slices of a score, as `harmo notes` lists them, and the places written as MEASURE.BEAT."""

import re
from dataclasses import dataclass

LINE = re.compile(r"^m(\S+)\s+(\S+)\s+(\S+)\s+len\s+(\S+)\s+level\s+\S+\s*(.*)$")
NEAR = 1e-3


@dataclass(frozen=True)
class Slice:
    measure: str
    beat: float
    start: float
    length: float
    notes: str
    line: str


def parse_slices(printed):
    """Reads the lines of `harmo notes SCORE start end`, one slice each, in the order in which the tables number them."""
    found = (LINE.match(line) for line in printed.splitlines())
    return [
        Slice(line[1], float(line[2]), float(line[3]), float(line[4]), line[5], line[0])
        for line in found
        if line
    ]


def time_of(slices, place):
    """Returns when a place comes, in quarter notes from the start, or raises ValueError where the score has none such."""
    measure, _, beat = str(place).partition(".")
    try:
        beat = float(beat or 1)
    except ValueError:
        raise ValueError(f"no beat: {place}") from None
    time = _start_of_measure(slices, measure) + beat - 1
    if beat < NEAR or time > slices[-1].start + slices[-1].length + NEAR:
        raise ValueError(f"no such place: {place}")
    return time


def end_of_reading(slices, to):
    """Returns when a reading stops that holds up to `to`, a place or `end` for the end of the score."""
    return slices[-1].start + slices[-1].length if to == "end" else time_of(slices, to)


def is_place(slices, place):
    """Returns whether a place exists in a score."""
    try:
        time_of(slices, place)
    except ValueError:
        return False
    return True


def _start_of_measure(slices, measure):
    starts = {}
    for piece in slices:
        starts.setdefault(piece.measure, piece.start - piece.beat + 1)
    if measure in starts:
        return starts[measure]
    return _between(starts, measure)


def _between(starts, measure):
    """Places a measure in which no note begins or ends, taking the measures around it for equally long."""
    numbered = {int(number): start for number, start in starts.items() if number.isdigit()}
    before = [number for number in numbered if measure.isdigit() and number < int(measure)]
    after = [number for number in numbered if measure.isdigit() and number > int(measure)]
    if not before or not after:
        raise ValueError(f"no measure {measure}")
    first, last = max(before), min(after)
    share = (int(measure) - first) / (last - first)
    return numbered[first] + share * (numbered[last] - numbered[first])


def slice_at(slices, time):
    """Returns the number of the slice that sounds at a time."""
    begun = [number for number, piece in enumerate(slices) if piece.start <= time + NEAR]
    if not begun:
        raise ValueError("no music begins by then")
    return begun[-1]


def slices_between(slices, start, end):
    """Returns (slice, quarter notes) for the slices from one time to another, or the one at `start` where `end` is None."""
    if end is None:
        return [(slice_at(slices, start), 1.0)]
    lengths = ((n, min(end, s.start + s.length) - max(start, s.start)) for n, s in enumerate(slices))
    return [(number, length) for number, length in lengths if length > NEAR]
