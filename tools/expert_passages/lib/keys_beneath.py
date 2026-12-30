"""Whether harmo says, as the author does, that a home key goes on beneath the key that the music visits.

harmo says so of the reading it ranks first, beside its readings (`key_beneath` in `table --json`), and names the chord from
home as well, as in "V7/iii". So an author who names the chord from the home key and harmo that ranks it first in the key
visited say the same. A version of harmo that has no such statement is counted as silent."""

import collections
import re

from lib import conventions
from lib import passages as written

AS_AUTHOR, HOME_ONLY, VISITED, ANOTHER, SILENT = (
    "as the author",
    "the author's key, another chord",
    "the author names only the key visited",
    "another key",
    "silent",
)
VERDICTS = (AS_AUTHOR, HOME_ONLY, VISITED, ANOTHER, SILENT)


def judge_key_beneath(moment, statements):
    """Returns what harmo says of the key for most of a moment, given as (statement or None, quarter notes), and how it
    stands to the author's reading."""
    said = _longest(statements)
    if said is None:
        return {"says": None, "verdict": SILENT}
    author = [written.parse(text, moment["asks"]) for text in written.main_accepts(moment)]
    from_home = f"{said['from_home']} in {said['home']}"
    return {"says": f"{said['says']} From there the chord is {from_home}.", "verdict": _verdict(author, said)}


def is_said(moment):
    """Returns whether harmo names the author's reading from the home key that goes on beneath."""
    return moment["key_beneath"]["verdict"] == AS_AUTHOR


def _longest(statements):
    lengths, by_name = collections.Counter(), {}
    for said, length in statements:
        name = said and (said["home"], said["from_home"])
        lengths[name] += length
        by_name.setdefault(name, said)
    return by_name[max(lengths, key=lengths.get)]


def _verdict(author, said):
    at_home = [reading for reading in author if reading.key == said["home"]]
    if any(reading.figure is None or _is_same(reading.figure, said["from_home"]) for reading in at_home):
        return AS_AUTHOR
    if at_home:
        return HOME_ONLY
    return VISITED if any(reading.key == said["key"] for reading in author) else ANOTHER


def _is_same(author, harmo):
    """Returns whether two figures name one chord of one degree, both plain or both read from the degree. A figure may name
    a degree of a degree, as V/ii/IV does."""
    (chord, *degrees), (other, *others) = _parts(author), _parts(harmo)
    try:
        return degrees == others and conventions.means(
            conventions.plain_figure(chord), conventions.plain_figure(other)
        )
    except ValueError:
        return False


def _parts(figure):
    chord, *degrees = re.sub(r"(\d)/(?=\d)", r"\1", figure.translate(conventions.SYMBOLS)).split("/")
    return [chord, *("V" if degree == "v" else degree for degree in degrees)]
