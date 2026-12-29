"""The rules of FORMAT.md, by which a passage file is checked."""

import re
from functools import cache

from lib import passages as written
from lib.paths import FORMAT
from lib.places import end_of_reading, is_place, time_of

REQUIRED = ("id", "source", "piece", "bars", "score", "kinds", "account", "moments")
OF_MOMENT = ("at", "asks", "accepts", "stated")
CHOICES = {
    "asks": ("reading", "key", "chord"),
    "stated": ("words", "label", "diagram"),
    "stands": ("chosen", "equal", "also possible"),
}
LONGEST_QUOTE = 25


@cache
def kinds_of_passage():
    line = re.search(r"\*\*Kinds of passage\*\*[^:]*: (.*)\.", FORMAT.read_text())[1]
    return {kind.strip() for kind in line.split(",")}


@cache
def kinds_of_reason():
    after = FORMAT.read_text().partition("**Kinds of reason:**")[2]
    cells = re.findall(r"^\| ([^|]+) \|", after, re.MULTILINE)
    return {cell.strip() for cell in cells if not cell.startswith(("---", "About"))}


def problems_of(passage, name, slices):
    """Returns what is wrong with a passage, whose file has a name, given the slices of its score or None."""
    if not isinstance(passage, dict):
        return ["the file holds no passage"]
    missing = [f"{field} is missing" for field in REQUIRED if not passage.get(field)]
    if not passage.get("page") and written.source_kind(passage) == "print":
        missing.append("page is missing, and only an analyst's note in a corpus has none")
    if missing:
        return missing
    found = [] if passage["id"] == name else [f"id {passage['id']} is not the file's name"]
    found += _kinds(passage) + _quote(passage)
    for moment in passage["moments"]:
        found += [f"moment {moment.get('at')}: {problem}" for problem in _moment(moment, slices)]
    for anew in passage.get("reconsiders") or []:
        found += [f"reconsiders {anew.get('at')}: {problem}" for problem in _reconsiders(anew, slices)]
    return found


def _kinds(passage):
    kinds = passage["kinds"]
    found = [f"no such kind of passage: {kind}" for kind in kinds if kind not in kinds_of_passage()]
    return found + ([] if 1 <= len(kinds) <= 3 else [f"{len(kinds)} kinds of passage, not one to three"])


def _quote(passage):
    length = len(str(passage.get("quote") or "").split())
    return [f"the quote has {length} words"] if length > LONGEST_QUOTE else []


def _moment(moment, slices):
    missing = [f"{field} is missing" for field in OF_MOMENT if not moment.get(field)]
    missing += ["reasons is missing"] if moment.get("reasons") is None else []
    if missing:
        return missing
    found = [
        f"{field} can't be {moment[field]}"
        for field in ("asks", "stated")
        if moment[field] not in CHOICES[field]
    ]
    if found:
        return found
    if moment.get("sure") is False and not moment.get("doubt"):
        found.append("not sure, but doubt doesn't say why")
    found += _places(moment, _places_in(moment), slices) + _accepts(moment)
    texts = [accept.get("reading") for accept in moment["accepts"]] + (moment.get("argued_against") or [])
    texts += [moment["decorates"].get("reading")] if moment.get("decorates") else []
    found += [problem for text in texts for problem in _reading(text, moment["asks"])]
    return found + [problem for reason in moment["reasons"] for problem in _reason(reason, slices)]


def _accepts(moment):
    stands = [accept.get("stands") for accept in moment["accepts"]]
    found = [f"stands can't be {name}" for name in stands if name not in CHOICES["stands"]]
    if not moment.get("decorates") and not {"chosen", "equal"} & set(stands):
        found.append("no reading is chosen or equal")
    both = {accept.get("reading") for accept in moment["accepts"]} & set(moment.get("argued_against") or [])
    return found + [f"both accepted and argued against: {text}" for text in both]


def _reading(text, asks):
    try:
        written.parse(str(text), asks)
    except ValueError as error:
        return [f"{error} (in {text!r})"]
    return []


def _reason(reason, slices):
    found = (
        [] if reason.get("kind") in kinds_of_reason() else [f"no such kind of reason: {reason.get('kind')}"]
    )
    found += [] if reason.get("says") else ["a reason says nothing"]
    return found + _places(reason, ("points_to",), slices)


def _places(entry, names, slices):
    given = [str(entry[name]) for name in names if entry.get(name) is not None]
    if slices is None:
        return []
    found = [f"no place {place} in the score" for place in given if not is_place(slices, place)]
    if (
        not found
        and entry.get("to") is not None
        and time_of(slices, entry["at"]) >= end_of_reading(slices, entry["to"])
    ):
        found.append(f"{entry['to']} doesn't come after {entry['at']}")
    return found


def _places_in(moment):
    return ("at",) if moment.get("to") == "end" else ("at", "to")


def _reconsiders(anew, slices):
    missing = [f"{field} is missing" for field in ("at", "then", "once") if not anew.get(field)]
    if missing:
        return missing
    found = _places(anew, ("at", "once"), slices)
    if not found and slices is not None and time_of(slices, anew["at"]) >= time_of(slices, anew["once"]):
        found.append(f"once ({anew['once']}) doesn't come after at ({anew['at']})")
    for name in ("first", "then"):
        found += _reading(anew[name], None) if anew.get(name) else []
    return found + (_reason(anew["because"], slices) if anew.get("because") else [])
