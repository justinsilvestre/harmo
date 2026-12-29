"""Says of an author's reason whether harmo's rules give it for the same reading, as far as the rules can tell."""

from functools import cache

import yaml

from lib import places
from lib.paths import REASONS_MAP

SIDES = ("for", "beside", "against")
GIVEN, NOT_GIVEN, UNTOLD = "given", "not given", "can't tell"


@cache
def reasons_map():
    return yaml.safe_load(REASONS_MAP.read_text())


def mapped_rules(map_=None):
    """Returns every name of a rule in the map."""
    map_ = map_ or reasons_map()
    entries = [rule for kind in map_["kinds"].values() for side in SIDES for rule in kind.get(side, [])]
    return {name_of(entry) for entry in entries} | set(map_["on_almost_every_reading"])


def name_of(entry):
    return entry if isinstance(entry, str) else entry["rule"]


def judge_reason(reason, considered, slices, map_=None):
    """Judges one reason. `considered` is (rows of the moment, whether a row is the author's, whether one is a reading
    that the author argues against)."""
    map_ = map_ or reasons_map()
    kind = map_["kinds"].get(reason["kind"], {"agrees": "partly"})
    verdict, why = _verdict(kind, considered, _pointed(reason, slices), map_["on_almost_every_reading"])
    return {"kind": reason["kind"], "says": reason.get("says"), "verdict": verdict, "why": why}


def _verdict(kind, considered, pointed, universal):
    if kind["agrees"] == "nothing":
        return NOT_GIVEN, "harmo has nothing like it"
    rows, is_author, is_argued = considered
    own = _whole(_best(row for row in rows if is_author(row)), rows)
    rivals = [row for row in rows if is_argued(row)]
    rival = _whole(_best(row for row in rows if not is_author(row)), rows)
    present = [entry for entry in kind.get("for", []) if _holds(entry, own)]
    for entry in present:
        if _tells_apart(entry, [*rivals, rival] if rival else rivals):
            return GIVEN, f"{name_of(entry)} speaks for this reading and not for its rivals"
        if name_of(entry) not in universal and _names(entry, own, pointed):
            return GIVEN, f"{name_of(entry)} names what the author points to"
    for entry in kind.get("beside", []):
        if any(
            row["rank"] is not None and row["notes"] == own["notes"] and _holds(entry, row) for row in rows
        ):
            return GIVEN, f"{name_of(entry)} says so of the same chord in another key"
    for entry in kind.get("against", []):
        if any(row["rank"] is None and _holds(entry, row) for row in rivals):
            return GIVEN, f"{name_of(entry)} rules out a reading that the author argues against"
    if present or kind["agrees"] != "closely":
        return UNTOLD, "can't tell from the rules"
    return NOT_GIVEN, "none of the rules that say so is there"


def _best(rows):
    return min((row for row in rows if row["rank"] is not None), key=lambda row: row["rank"], default=None)


def _whole(row, rows):
    """Adds to a reading that is another name for a chord the reasons of the reading that took the earlier steps."""
    if row is None or not row["through"]:
        return row
    name = (row["through"]["figure"], row["through"]["key"])
    earlier = [
        reason for other in rows if (other["figure"], other["key"]) == name for reason in other["reasons"]
    ]
    return {**row, "reasons": [*row["reasons"], *earlier]}


def _found(entry, row):
    """Returns the reasons and the preference of a row that an entry of the map names."""
    words = "" if isinstance(entry, str) else entry.get("words", "")
    given = [*row["reasons"], *([row["preferred"]] if row["preferred"] else [])]
    return [reason for reason in given if reason["rule"] == name_of(entry) and words in reason["says"]]


def _holds(entry, row):
    return bool(_found(entry, row))


def _tells_apart(entry, rivals):
    return bool(rivals) and not any(_holds(entry, rival) for rival in rivals)


def _pointed(reason, slices):
    """Returns the start and end of the slice that the author points to, or None."""
    if not reason.get("points_to"):
        return None
    found = slices[places.slice_at(slices, places.time_of(slices, reason["points_to"]))]
    return found.start, found.start + found.length


def _names(entry, row, pointed):
    """Returns whether a rule names a note struck in the slice that the author points to."""
    if pointed is None:
        return False
    onsets = [note["onset"] for reason in _found(entry, row) for note in reason.get("notes", [])]
    return any(pointed[0] - places.NEAR <= onset < pointed[1] - places.NEAR for onset in onsets)
