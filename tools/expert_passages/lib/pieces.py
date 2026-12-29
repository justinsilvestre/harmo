"""Tells whether two mentions of a piece mean the same music, by its number in a catalogue and its movement, or by its
title. In doubt they do: where one mention names no number or no movement, it stands for any."""

import re
import unicodedata
from dataclasses import dataclass, replace
from functools import cache

import yaml

from lib.paths import PIECE_NAMES

# Clara Schumann and Robert Franz share a name with others, so each has one word of their own.
OTHER_SPELLINGS = {
    "tschaikowsky": "tchaikovsky", "tchaikowsky": "tchaikovsky", "clara schumann": "claraschumann",
    "schumann clara": "claraschumann", "schumann-clara": "claraschumann", "robert franz": "robertfranz",
    "franz-robert": "robertfranz", "franz, robert": "robertfranz", "schumann, clara": "claraschumann",
}  # fmt: skip
NUMBER = r"\s*,?\s*(?:(?:no|nr|n)\.?|#|/)\s*(\d+)"
# The catalogues, with the composer whom one implies.
CATALOGUES = [
    ("op", re.compile(rf"\bop(?:us|p)?\.?\s*(?:posth?\.?\s*)?(\d+)[ab]?(?:{NUMBER})?(?![\d.]*\d)"), None),
    ("k", re.compile(r"\bkv?\.?\s?(\d{1,3})\b(?!\.\d)"), "mozart"),
    ("bwv", re.compile(r"\bbwv\.?\s*(\d+)\b"), "bach"),
    ("d", re.compile(rf"\bd\.?\s?(\d{{2,3}})\b(?:{NUMBER})?"), "schubert"),
    ("hob", re.compile(r"\bhob(?:oken)?\.?\s*([ivx]+)\s*[:/. ]\s*(\d+)"), "haydn"),
    ("woo", re.compile(r"\bwoo\.?\s*(\d+)\b"), "beethoven"),
    ("hwv", re.compile(r"\bhwv\.?\s*(\d+)\b"), "handel"),
    ("rv", re.compile(r"\brv\.?\s*(\d+)\b"), "vivaldi"),
    ("chorale", re.compile(r"\bchorales?,?\s*(?:no\.?\s*)?(\d{1,3})\b"), "bach"),
    ("chorale", re.compile(r"\briemenschneider\s*(?:no\.?\s*)?(\d{1,3})\b"), "bach"),
    ("bwv", re.compile(r"\bcantata\s*(?:no\.?\s*)?(\d{1,3})\b"), "bach"),
    ("madrigals", re.compile(rf"\bmadrigals,?\s*book\s*(\d+)(?:{NUMBER})?"), "monteverdi"),
    ("symphony", re.compile(r"\bsymphony\s*(?:no\.?\s*)?(\d{1,3})\b"), None),
    ("sonata", re.compile(r"\bsonata\s*(?:no\.?\s*)?(\d{1,2})\b"), None),
]
WELL_TEMPERED = re.compile(r"well[ -]tempered clavier\W*(?:book\s*)?(ii|i|2|1)\b|\bwtc\W*(ii|i|2|1)\b")
TONIC = re.compile(r"\bin ([a-g])\W?(flat|sharp|b\b|#)?\W*(major|minor)")
MOVEMENT = re.compile(
    r"^\W*(?:in [a-g][^,(/]*)?\W*(?:(?:[a-z]+ )*movement (\d)|mvt\.? (\d)|(viii|vii|vi|iv|v|iii|ii|i)\b(?!\W?\d|°)"
    r"|(first|second|third|fourth) movement|(finale)\b)"
)
SEMITONES = {"c": 0, "d": 2, "e": 4, "f": 5, "g": 7, "a": 9, "b": 11}
ROMAN = {
    numeral: place for place, numeral in enumerate(("i", "ii", "iii", "iv", "v", "vi", "vii", "viii"), 1)
}
ORDINALS = {word: place for place, word in enumerate(("first", "second", "third", "fourth"), 1)}


@dataclass(frozen=True)
class Work:
    composer: str | None
    catalogue: str
    number: int
    part: int | None = None
    movement: int | None = None

    def may_be(self, other):
        return (self.catalogue, self.number) == (other.catalogue, other.number) and all(
            mine is None or theirs is None or mine == theirs
            for mine, theirs in (
                (self.composer, other.composer),
                (self.part, other.part),
                (self.movement, other.movement),
            )
        )


@dataclass(frozen=True)
class Piece:
    """What a mention tells of a piece. `corpus` is its id there, or None."""

    corpus: str | None
    composers: frozenset
    works: frozenset
    title: frozenset

    def is_same(self, other):
        if self.corpus and self.corpus == other.corpus:
            return True
        numbered = [(mine, theirs) for mine in self.works for theirs in other.works]
        if any(mine.may_be(theirs) for mine, theirs in numbered):
            return True
        if any(
            (mine.composer, mine.catalogue) == (theirs.composer, theirs.catalogue)
            for mine, theirs in numbered
        ):
            return False
        return bool(self.composers & other.composers) and _is_same_title(self.title, other.title)


def _is_same_title(one, other):
    return bool(one and other) and (one <= other or other <= one)


@cache
def read_piece(text, corpus=None):
    """Reads a mention of a piece, and its id in the corpus where it has one."""
    texts = [plain(text or ""), *([plain_id(corpus)] if corpus else [])]
    works = _most_telling({work for each in texts for work in (*works_in(each), *_nicknamed(each))})
    composers = frozenset(name for each in texts for name in _composers(each))
    titles = [_title(each) for each in texts]
    return Piece(corpus, composers, works, next((title for title in titles if title), frozenset()))


def _most_telling(works):
    """Leaves out a work whose part or movement is open where the same mention tells it."""
    return frozenset(work for work in works if not any(_tells_more(other, work) for other in works))


def _tells_more(one, other):
    is_same = (one.composer, one.catalogue, one.number) == (other.composer, other.catalogue, other.number)
    told, untold = (one.part, one.movement), (other.part, other.movement)
    return (
        is_same
        and told != untold
        and all(more == less or less is None for more, less in zip(told, untold, strict=True))
    )


def plain(text):
    """Returns a text without accents, capitals and underscores."""
    bare = "".join(c for c in unicodedata.normalize("NFKD", text) if not unicodedata.combining(c))
    bare = bare.lower().replace("_", " ").replace("ß", "ss")
    for spelling, name in OTHER_SPELLINGS.items():
        bare = bare.replace(spelling, name)
    return bare


def plain_id(corpus):
    """Rewrites an id of the corpus as a mention: its number within a collection, or its movement, is told as such."""
    words = plain(corpus).replace("-", " ").replace("/", " ")
    words = re.sub(r"\b(op|no|k|bwv|woo)(\d)", r"\1 \2", words)
    words = re.sub(r"\b0+(\d)", r"\1", words)
    if words.startswith(("openscore", "keyboard other", "early choral")):
        return re.sub(r"\b((?:op|d|madrigals book) \d+) (\d+)\b", r"\1 no \2", words)
    return re.sub(r"(\d[ab]?(?: [a-z][a-z ]*)?) (\d)$", r"\1 movement \2", words)


def works_in(text):
    """Returns the works that a plain text names by number or by their place in the Well-Tempered Clavier."""
    found = set(_well_tempered(text))
    for name, pattern, implied in CATALOGUES:
        for match in pattern.finditer(text):
            work = _work(name, match, implied or _composer_near(text, match.start()))
            work = replace(work, movement=_movement(text[match.end() : match.end() + 40]))
            found |= {work, *_other_numbers(work)}
    return found


def _nicknamed(text):
    for nickname, meaning in _names()["nicknames"].items():
        for match in re.finditer(rf"\b{nickname}\b", text):
            yield replace(_named(meaning), movement=_movement(text[match.end() : match.end() + 40]))


@cache
def _names():
    return yaml.safe_load(PIECE_NAMES.read_text())


def _work(name, match, composer):
    if name == "hob":
        return Work(composer, f"hob {match[1]}", int(match[2]))
    part = match[2] if match.re.groups > 1 else None
    return Work(composer, name, int(match[1]), int(part) if part else None)


def _named(meaning):
    composer, catalogue, number, *part = meaning.split()
    return Work(composer, catalogue, int(number), int(part[0]) if part else None)


def _other_numbers(work):
    """Yields the same work under the number it has in another catalogue."""
    meaning = _names()["numbered"].get(f"{work.composer} {work.catalogue}", {}).get(work.number)
    if meaning:
        yield replace(_named(f"{work.composer} {meaning}"), movement=work.movement)
    if work.catalogue == "hob xvi":
        yield replace(work, catalogue="sonata")
    if work.catalogue == "hob i":
        yield replace(work, catalogue="symphony")


def _composers(text):
    return {match[0] for match in _composer_pattern().finditer(text)}


@cache
def _composer_pattern():
    return re.compile(rf"\b(?:{'|'.join(_names()['composers'].split())})\b")


def _composer_near(text, place):
    """Returns the composer named last before a place, or else first after it, within a sentence or so."""
    before = list(_composer_pattern().finditer(text, max(place - 160, 0), place))
    after = _composer_pattern().search(text, place, place + 60)
    return before[-1][0] if before else after[0] if after else None


def _movement(after):
    found = MOVEMENT.match(after)
    if not found:
        return None
    figure = found[1] or found[2]
    return int(figure) if figure else ROMAN.get(found[3]) or ORDINALS.get(found[4])


def _well_tempered(text):
    """Yields the BWV numbers of preludes and fugues, which go by number in their book or by key."""
    for match in WELL_TEMPERED.finditer(text):
        first = 846 if (match[1] or match[2]) in ("i", "1") else 870
        around = text[max(match.start() - 60, 0) : match.end() + 60]
        after = re.match(r"\W*(?:no\.?\s*|prelude\s*|fugue\s*)*(\d{1,2})\b", text[match.end() :])
        key = TONIC.search(around)
        place = int(after[1]) if after else _place_of_key(key) if key else None
        if place and place <= 24:
            yield Work("bach", "bwv", first + place - 1)


def _place_of_key(key):
    letter, shift, mode = key.groups()
    tone = SEMITONES[letter] + {"flat": -1, "b": -1, "sharp": 1, "#": 1}.get(shift, 0)
    return 2 * (tone % 12) + (2 if mode == "minor" else 1)


def _title(text):
    """Returns the telling words of a title, without composers, numbers and words that many titles share."""
    text = re.split(r"\b(?:bars?|mm?\.|measures?)\s*\d", text)[0]
    words = set(re.findall(r"[a-z]{4,}", re.sub(r"\([^)]*\)", " ", text)))
    return frozenset(
        words - set(_names()["words of many titles"].split()) - set(_names()["composers"].split())
    )
