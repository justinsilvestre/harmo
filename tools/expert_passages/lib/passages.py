"""Reads the passages, as FORMAT.md writes them, and the readings that they name."""

import json
import re
from dataclasses import dataclass
from functools import cache
from pathlib import Path

import yaml

from lib import readings
from lib.paths import DATA, PASSAGES, SCORES

CORPUS_NOTE = re.compile(
    r"when in rome|corpus|corpora|dcml|annotat|analysis\.txt|\.hrm\b|github", re.IGNORECASE
)


@dataclass(frozen=True)
class Collection:
    """A set of passages with the scores written for it."""

    passages: Path = PASSAGES
    scores: Path = SCORES

    def files(self):
        return sorted(self.passages.rglob("*.yaml"))

    def read(self):
        return [load(path) for path in self.files()]

    def score_of(self, passage):
        """Returns the score file of a passage, or raises ValueError."""
        kind, name = next(iter(passage["score"].items()))
        found = {
            "corpus": _corpus_score,
            "data": lambda name: DATA / name,
            "file": lambda name: self.scores / name,
        }
        if kind not in found:
            raise ValueError(f"no such kind of score: {kind}")
        path = found[kind](name)
        if not path.is_file():
            raise ValueError(f"no score {name}")
        return path


def load(path):
    return yaml.safe_load(Path(path).read_text())


def source_kind(passage):
    """Tells analyses in print from the notes that analysts left in a corpus."""
    return "corpus notes" if CORPUS_NOTE.search(str(passage["source"])) else "print"


@cache
def manifest():
    return {piece["id"]: piece for piece in json.loads((DATA / "manifest.json").read_text())}


def _corpus_score(name):
    if name not in manifest():
        raise ValueError(f"no piece {name} in the manifest")
    return DATA / manifest()[name]["score"]


def main_accepts(moment):
    """Returns the readings of which one must come first: the author's choice, or the equals where they don't choose.
    Where a chord only decorates another, the main chord is looked for."""
    if moment.get("decorates"):
        return [moment["decorates"]["reading"]]
    chosen = [
        accept["reading"] for accept in moment["accepts"] if accept.get("stands") in ("chosen", "equal")
    ]
    return chosen or [moment["accepts"][0]["reading"]]


def other_accepts(moment):
    main = main_accepts(moment)
    return [accept for accept in moment["accepts"] if accept["reading"] not in main]


def named_readings(passage):
    """Yields (text, what is asked or None) for every reading that a passage names."""
    for moment in passage["moments"]:
        asks = moment["asks"]
        texts = [accept["reading"] for accept in moment["accepts"]] + (moment.get("argued_against") or [])
        yield from ((text, asks) for text in texts)
        if moment.get("decorates"):
            yield moment["decorates"]["reading"], asks
    for anew in passage.get("reconsiders") or []:
        yield from ((anew[name], None) for name in ("first", "then") if anew.get(name))


def unnamed_in(passages):
    """Returns the readings written in a way that harmo's notation has no place for, as the author writes them."""
    named = {(text, asks) for passage in passages for text, asks in named_readings(passage)}
    return sorted(text for text, asks in named if not parse(text, asks).is_named)


def names_for_harmo(passages):
    """Returns the names of the full readings in some passages, by which harmo can be asked for them."""
    found = {parse(text, asks).name() for passage in passages for text, asks in named_readings(passage)}
    return sorted(found - {None})


def parse(text, asks):
    """Reads one of a passage's readings. A key or chord given in full where only it is asked still counts as that."""
    if asks in ("key", "chord") and " in " in text:
        whole = readings.parse_reading(text)
        return readings.Reading(key=whole.key) if asks == "key" else whole
    return readings.parse_reading(text, asks)
