"""Whether harmo says, as the author does, that a chord only decorates another, which goes on beneath it.

harmo says so of the reading it ranks first, beside its readings (`beneath` in `table --json`). A version of harmo that has
no such statement is counted as silent."""

import collections

from lib import conventions
from lib import passages as written

AS_AUTHOR, ANOTHER, SILENT = "as the author", "another chord", "silent"
VERDICTS = (AS_AUTHOR, ANOTHER, SILENT)


def judge_beneath(moment, statements):
    """Returns what harmo says goes on beneath for most of a moment, given as (statement or None, quarter notes), and
    whether that is the author's chord, whatever its inversion and seventh. That is their main chord where they hear the
    chord as decorating, or else the chord they name. `demotes` tells that harmo gives the chord they name as decorating
    another, though they say nothing of the kind. A cadential six-four delays its dominant for every author, so it doesn't
    count there."""
    said = _longest(statements)
    if said is None:
        return {"says": None, "verdict": SILENT, "demotes": False}
    author = [written.parse(text, moment["asks"]) for text in written.main_accepts(moment)]
    is_same = _names(author, said["main"])
    is_given_work = not moment.get("decorates") and said["how"] != "cadential_six_four"
    demotes = is_given_work and not is_same and _names(author, said["reading"])
    return {"says": said["says"], "verdict": AS_AUTHOR if is_same else ANOTHER, "demotes": demotes}


def is_said(moment):
    """Returns whether harmo says that the author's main chord goes on beneath the one that decorates it."""
    return bool(moment.get("decorates")) and moment["beneath"]["verdict"] == AS_AUTHOR


def _longest(statements):
    lengths, by_name = collections.Counter(), {}
    for said, length in statements:
        name = said and (said["main"]["key"], conventions.split_figure(said["main"]["figure"])[0])
        lengths[name] += length
        by_name.setdefault(name, said)
    return by_name[max(lengths, key=lengths.get)]


def _names(author, reading):
    return any(
        wanted.figure
        and wanted.is_named
        and wanted.key == reading["key"]
        and conventions.same_numeral(wanted.figure, reading["figure"])
        for wanted in author
    )
