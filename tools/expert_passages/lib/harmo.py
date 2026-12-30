"""Runs a harmo binary and reads what it prints. Nothing here depends on the version of harmo beyond `table --json`,
whose slices carry no places, and `notes`, which gives them."""

import gzip
import hashlib
import json
import re
import subprocess
import threading
from dataclasses import dataclass
from pathlib import Path

from lib import places
from lib.paths import ROOT, SMALL_SCORE

WHOLE_PIECE = 100000
REFUSED = re.compile(r'no reading named "([^"]*)"')


class HarmoError(Exception):
    """harmo could not do what it was asked."""


@dataclass(frozen=True)
class Harmo:
    """A binary, and the folder where its analyses are kept, or None to keep none."""

    binary: Path
    cache: Path | None = None

    def digest(self):
        return _digest(self.binary.read_bytes())

    def slices(self, score):
        return places.parse_slices(self._run("notes", str(score), "start", "end"))

    def tables(self, score, slices, readings=(), lag=None):
        """Returns {slice: moment} for the slices asked, each reading named having a row wherever it stopped.
        `lag` is how many quarter notes are heard after each moment; without it, harmo's own two bars."""
        asked = [part for name in readings for part in ("--reading", name)]
        options = [*asked, *([] if lag is None else ["--offer-lag", f"{lag:g}"])]
        return self._kept(
            (score, sorted(slices), options), lambda: self._tables(score, None, options, slices)
        )

    def table_at(self, score, place, lag):
        """Returns the moment at a place, once `lag` quarter notes more have been heard."""
        options = ["--offer-lag", f"{lag:.6g}"]
        found = self._kept((score, place, options), lambda: self._tables(score, place, options, None))
        return next(iter(found.values()))

    def explain(self, score, place, readings):
        asked = [part for name in readings for part in ("--reading", name)]
        return self._run("explain", str(score), place, *asked, "--trace", "--offer-lag", str(WHOLE_PIECE))

    def unwritable(self, readings):
        """Returns those of the readings that harmo's notation has no name for."""
        left, refused = sorted(set(readings)), []
        while left:
            asked = [part for name in left for part in ("--reading", name)]
            try:
                self._run("table", str(SMALL_SCORE), "1.1", "--json", *asked)
                break
            except HarmoError as error:
                name = _refused(str(error))
                if name not in left:
                    raise
                left.remove(name)
                refused.append(name)
        return refused

    def lacks(self, rules):
        """Returns the names of rules that stand nowhere in the binary."""
        contents = self.binary.read_bytes()
        return sorted(rule for rule in rules if rule.encode() not in contents)

    def _tables(self, score, place, options, slices):
        printed = self._run("table", str(score), *([place] if place else []), "--json", *options)
        return decode(json.loads(printed), slices)

    def _kept(self, request, make):
        if self.cache is None:
            return make()
        score, *rest = request
        name = f"{_digest(Path(score).read_bytes())}-{_digest(json.dumps(rest).encode())}.json.gz"
        path = self.cache / self.digest() / name
        if not path.exists():
            path.parent.mkdir(parents=True, exist_ok=True)
            partial = path.with_suffix(f".{threading.get_ident()}.partial")
            partial.write_bytes(gzip.compress(json.dumps(make()).encode(), 6))
            partial.replace(path)
        return {
            int(number): moment for number, moment in json.loads(gzip.decompress(path.read_bytes())).items()
        }

    def _run(self, *arguments):
        ran = subprocess.run(
            [str(self.binary), *arguments], cwd=ROOT, capture_output=True, text=True, check=False
        )
        if ran.returncode != 0:
            raise HarmoError(next(iter(ran.stderr.strip().splitlines()), "harmo failed"))
        return ran.stdout


def _digest(contents):
    return hashlib.sha256(contents).hexdigest()[:12]


def _refused(message):
    """Returns the reading that harmo says it cannot write, as it was asked for."""
    found = REFUSED.search(message)
    key, _, figure = found[1].partition(": ") if found else ("", "", "")
    return f"{figure} in {key}"


def decode(document, slices=None):
    """Returns {slice: moment}, each row with its reading and reasons in place of their numbers."""
    wanted = (
        document["moments"]
        if slices is None
        else [m for m in document["moments"] if m["slice"] in set(slices)]
    )
    return {
        moment["slice"]: {
            "until": moment["until"],
            "given": moment.get("given", moment["until"]),
            "rows": [_row(row, document) for row in moment["rows"]],
            "beneath": document["beneath"][moment["beneath"]] if "beneath" in moment else None,
            "keys_beneath": _keys_beneath(moment, document),
        }
        for moment in wanted
    }


def _keys_beneath(moment, document):
    """Returns what harmo says of the key at a moment, a list, each with the chord there named from home."""
    said = [document["keys_beneath"][place] for place in moment.get("keys_beneath", [])]
    names = ("key", "home", "says")
    return [
        {**{name: one[name] for name in names}, "from_home": _chord_from_home(one, moment)} for one in said
    ]


def _chord_from_home(said, moment):
    return next(c["from_home"] for c in said["chords"] if c["slices"][0] <= moment["slice"] < c["slices"][1])


def _row(row, document):
    reasons = [document["reasons"][number] for number in row["reasons"]]
    through, preferred = row.get("through"), row.get("preferred")
    return {
        **document["readings"][row["reading"]],
        "rank": row.get("rank"),
        "reasons": [_reason(reason, document) for reason in reasons],
        "preferred": None if preferred is None else document["preferences"][preferred],
        "through": None if through is None else document["readings"][through],
    }


def _reason(reason, document):
    notes = [document["notes"][number] for number in reason.get("notes", [])]
    kept = {name: reason[name] for name in ("rule", "stops", "short", "says", "slice")}
    return {**kept, "step": document["steps"][reason["step"]]["name"], "notes": notes}
