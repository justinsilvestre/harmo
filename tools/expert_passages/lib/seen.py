"""Tells which pieces were worked on before: in the list of passages used, or by name in the project's own files."""

import re
from dataclasses import dataclass
from functools import cache, cached_property
from pathlib import Path

from lib import passages as written
from lib.paths import ROOT
from lib.pieces import plain, read_piece, works_in

NOT_USED = "listed only"
NAMING_FOLDERS = ("docs", "crates", "tools/practical")
TEXTS = {".md", ".rs", ".json", ".txt", ".py", ".toml", ".tsv", ".jsonl", ".yaml", ".patch"}
CORPUS_PATH = re.compile(r"(?:.*/Corpus/)?(\w[^ ]*?)/(?:analysis\w*|score)\.\w+$")
CORPUS_ID = re.compile(r"[a-z][a-z0-9]*(?:-[a-z0-9]+){2,}")
BOOKS = {
    "aldwell": ("aldwell", "asc"),
    "kostka": ("kostka", "kpa"),
    "burstein": ("burstein", "b&s"),
    "caplin cadence": ("cadence",),
    "caplin form": ("classical form", "cf"),
    "piston": ("piston",),
    "temperley": ("temperley",),
    "rothstein": ("rothstein",),
    "pitch space": ("pitch space",),
    "generative theory": ("generative theory",),
}


@dataclass(frozen=True)
class Seen:
    """What was worked on before: the rows of the list of passages used, and the works named by number in the project's
    files."""

    used: tuple
    works_named: frozenset

    @cached_property
    def _pieces(self):
        return [piece_of(row.get("piece"), row.get("score") or row.get("source")) for row in self.used]

    def is_used(self, passage):
        piece = piece_of_passage(passage)
        return any(piece.is_same(other) for other in self._pieces) or any(
            is_same_page(passage, row)
            for row, other in zip(self.used, self._pieces, strict=True)
            if not other.works and not other.title
        )

    def is_named(self, passage):
        works = piece_of_passage(passage).works
        return any(work.may_be(named) for work in works for named in self.works_named)


def corpus_part(passage):
    """Tells whether a passage is on a test piece of the benchmark, on one of `tune`, or on none, by whatever name."""
    piece = piece_of_passage(passage)
    if any(piece.is_same(other) for other in _pieces_of_corpus(is_test=True)):
        return "test"
    return (
        "tune"
        if any(piece.is_same(other) for other in _pieces_of_corpus(is_test=False))
        else "outside the corpus"
    )


@cache
def _pieces_of_corpus(is_test):
    pieces = written.manifest().values()
    return [
        piece_of(None, p["id"])
        for p in pieces
        if is_test == any(name.startswith("anet-test") for name in p["sets"])
    ]


def rows_that_count(rows):
    return tuple(row for row in rows if row["why"] != NOT_USED)


def piece_of(text, score=None):
    """Reads a piece named in a row, by its text and by the id or path of its score."""
    score = str(score or "")
    path = CORPUS_PATH.match(score)
    corpus = path[1] if path else score if CORPUS_ID.fullmatch(score) else None
    return read_piece(text, _as_id(corpus) if corpus else None)


def piece_of_passage(passage):
    kind, name = next(iter(passage["score"].items()))
    if kind == "file":
        return read_piece(passage["piece"])
    return read_piece(passage["piece"], name if kind == "corpus" else _as_id(CORPUS_PATH.sub(r"\1", name)))


def _as_id(path):
    """Writes a path of When in Rome as the manifest writes its ids."""
    bare = plain(path).replace(" ", "-")
    return re.sub(r"[^a-z0-9]+", "-", bare).strip("-")


def is_same_page(passage, row):
    """Returns whether a passage stands on a page of the same book that a row names without naming the piece."""
    texts = (f"{row.get('source') or ''} {row.get('piece') or ''}", str(passage["source"]))
    theirs, ours = (book_of(text) for text in texts)
    pages = (
        f"{row.get('page') or ''} {row.get('piece') or ''}" if row.get("source") is None else str(row["page"])
    )
    return ours is not None and ours == theirs and bool(pages_in(pages) & pages_in(str(passage["page"])))


def book_of(text):
    text = plain(text)
    named = (
        book
        for book, names in BOOKS.items()
        if any(re.search(rf"\b{re.escape(name)}\b", text) for name in names)
    )
    return next(named, None)


def pages_in(text):
    """Returns the pages of a text such as "pp. 229-30, Ex. 5.11", without the numbers of examples and notes."""
    text = re.sub(r"\(.*?\)|\b(?:ex|fig|n|nn|example|table)s?\.?\s*[\d.\-–]+\w?.*", " ", text.lower())
    pages = set()
    for first, last in re.findall(r"\b(\d{1,3})(?:\s*[-–]\s*(\d{1,3}))?\b", text):
        last = first[: len(first) - len(last)] + last if last else first
        pages |= set(range(int(first), int(last) + 1))
    return pages


def read_names(root=ROOT, folders=NAMING_FOLDERS):
    """Returns the works named by number in the project's files. The ids of the corpus don't count: the samples of blind
    judges hold those of most pieces, and to be drawn there is no use of a passage."""
    files = (path for folder in folders for path in Path(root, folder).rglob("*") if path.suffix in TEXTS)
    texts = (CORPUS_ID.sub(" ", path.read_text(errors="ignore")) for path in files)
    return frozenset(work for text in texts for work in works_in(plain(text)))
