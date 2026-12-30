"""Runs harmo on the passages and judges each. The passages on one score are judged together, since harmo is run once on it."""

import collections
import re
from concurrent.futures import ThreadPoolExecutor

from lib import grounds, moments, seen
from lib import passages as written
from lib.harmo import WHOLE_PIECE, HarmoError
from lib.reconsider import judge_reconsidering

# What a faulty passage may raise.
FAULTS = (HarmoError, ValueError, LookupError, TypeError, AttributeError, StopIteration, OSError)
PLACE_IN_PIECE = re.compile(r"[,(]?\s*\b(bars?|mm?\.|measures?)\s*\d.*$", re.IGNORECASE)


def evaluate(collection, harmo, jobs=4, tell=lambda _: None):
    """Returns the result of every passage of a collection, in the order of their ids. One that can't be judged keeps
    the reason in `error`."""
    by_score = collections.defaultdict(list)
    results = []
    for passage in collection.read():
        try:
            by_score[collection.score_of(passage)].append(passage)
        except (ValueError, KeyError) as error:
            results.append({**describe(passage), "error": str(error)})
    with ThreadPoolExecutor(jobs) as pool:
        judged = pool.map(lambda item: judge_score(*item, harmo), by_score.items())
        for number, found in enumerate(judged, 1):
            results += found
            tell(f"{number} of {len(by_score)} scores")
    return sorted(results, key=lambda result: result["id"])


def describe(passage):
    """Returns what the report needs to know of a passage."""
    kept = {
        name: passage.get(name)
        for name in (
            "id",
            "source",
            "page",
            "piece",
            "kinds",
            "score",
            "seen_before",
            "pattern",
            "score_unconfirmed",
        )
    }
    return {
        **kept,
        "piece_key": piece_key(passage),
        "from": written.source_kind(passage),
        "part": seen.corpus_part(passage),
    }


def piece_key(passage):
    """Returns what the passages on one piece share: its score in the corpus, or its name without the bars."""
    kind, name = next(iter(passage["score"].items()))
    return name if kind != "file" else PLACE_IN_PIECE.sub("", str(passage["piece"])).strip().lower()


def judge_score(score, passages, harmo):
    try:
        return _judge_all(score, passages, harmo)
    except FAULTS as error:
        # Where several passages share a score, each is tried alone, so that only the faulty one is lost.
        if len(passages) > 1:
            return [result for passage in passages for result in judge_score(score, [passage], harmo)]
        return [{**describe(passages[0]), "error": f"{type(error).__name__}: {error}"}]


def _judge_all(score, passages, harmo):
    slices = harmo.slices(score)
    names = written.names_for_harmo(passages)
    refused = harmo.unwritable(names)
    asked = [name for name in names if name not in refused]
    wanted = {number for p in passages for m in p["moments"] for number, _ in moments.span_of(m, slices)}
    tables = {
        "end": harmo.tables(score, wanted, asked, WHOLE_PIECE),
        "two_bars": harmo.tables(score, wanted, asked),
    }
    return [_judge(passage, (score, slices, tables, refused), harmo) for passage in passages]


def _judge(passage, heard, harmo):
    score, slices, tables, refused = heard
    judged = [moments.judge_moment(moment, slices, tables, refused) for moment in passage["moments"]]
    anew = [_reconsider(entry, harmo, (score, slices, refused)) for entry in passage.get("reconsiders") or []]
    return {**describe(passage), "score_file": str(score), "moments": judged, "reconsiders": anew}


def _reconsider(entry, harmo, heard):
    score, slices, refused = heard
    named = [written.parse(entry[name], None) for name in ("first", "then") if entry.get(name)]
    if not all(moments.is_nameable(reading, refused) for reading in named):
        kept = {name: entry.get(name) for name in ("at", "first", "then", "once")}
        return {**kept, "later": None, "outcome": "harmo has no name for it"}
    found = judge_reconsidering(entry, harmo, score, slices)
    if not entry.get("because") or found["later"] is None:
        return found
    table = harmo.table_at(score, str(entry["at"]), WHOLE_PIECE)
    then = written.parse(entry["then"], None)
    first = written.parse(entry["first"], None) if entry.get("first") else None
    considered = (table["rows"], then.is_said_by, first.is_said_by if first else lambda _: False)
    if not any(row["rank"] is not None and then.is_said_by(row) for row in table["rows"]):
        return found
    return {**found, "because": grounds.judge_reason(entry["because"], considered, slices)}
