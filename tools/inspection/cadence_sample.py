"""Draws the sample of cadence and phrase-ending errors for the cadence survey.

usage: uv run tools/inspection/cadence_sample.py PROBE.jsonl LONE.jsonl > places.json

PROBE.jsonl is what `harmo probe-cadences --set tune` prints and LONE.jsonl what
`harmo probe-cadences --set tune --lone` prints. The sample is drawn with a fixed seed, a fixed
number of sites from each kind of error in each corpus (QUOTAS), at most one site of a kind from
any piece. It prints one place per site as `viewer/e2e/cadenceShots.mjs` reads them: a name, the
piece, the time in quarter notes, and what the probe says about the site.
"""

import json
import pathlib
import random
import sys

import corpus
import score_notes

SEED = 20261208

# (corpus, kind of error, number of sites). A kind is `false TYPE`, a detection that matches no label;
# `missed TYPE`, a label that no detection matches; `TYPE as TYPE`, a label matched by another type;
# or `false ending` and `missed ending` for phrase endings of the reading ranked first at the end.
QUOTAS = [
    ("MPS", "false IAC", 4),
    ("MPS", "false HC", 4),
    ("MPS", "false PAC", 3),
    ("MPS", "missed PAC", 3),
    ("MPS", "PAC as IAC", 1),
    ("MPS", "missed HC", 4),
    ("MPS", "HC as IAC", 1),
    ("MPS", "missed IAC", 2),
    ("MPS", "missed EC", 2),
    ("MPS", "EC as IAC", 2),
    ("MPS", "missed DC", 2),
    ("MPS", "false ending", 3),
    ("MPS", "missed ending", 3),
    ("BPS", "false IAC", 2),
    ("BPS", "false HC", 2),
    ("BPS", "missed PAC", 2),
    ("BPS", "missed IAC", 2),
    ("chorales", "false PAC", 1),
    ("chorales", "false IAC", 1),
    ("chorales", "false HC", 1),
    ("chorales", "missed phrase end", 3),
    ("TAVERN", "false PAC", 1),
    ("TAVERN", "false HC", 1),
    ("TAVERN", "missed phrase end", 2),
]


def corpus_of(piece):
    if piece.startswith("piano-sonatas-mozart"):
        return "MPS"
    if piece.startswith("piano-sonatas-beethoven"):
        return "BPS"
    if piece.startswith("variations-and-grounds"):
        return "TAVERN"
    return "chorales"


def cadence_kind(site):
    if site["site"] == "false":
        return f"false {site['detected']}"
    if site["detected"] is None:
        return f"missed {site['label']}"
    if site["detected"] == site["label"] or site["label"] == "phrase end":
        return None
    return f"{site['label']} as {site['detected']}"


def cadence_sites(probe):
    for site in probe:
        kind = cadence_kind(site)
        if kind:
            yield corpus_of(site["piece"]), kind, site


def measure_starts(score):
    """Returns the time, in quarter notes, at which each measure number of a score first begins."""
    lengths, numbers = [], []
    for part in score_notes.score_root(score).findall("part"):
        state = score_notes.new_state()
        for index, measure in enumerate(part.findall("measure")):
            length = score_notes.measure_notes(measure, state)[1]
            if index == len(lengths):
                lengths.append(0.0)
                numbers.append(measure.get("number"))
            lengths[index] = max(lengths[index], length)
    starts, time = {}, 0.0
    for number, length in zip(numbers, lengths):
        starts.setdefault(number, time)
        time += length
    return starts


def labeled_endings(entry):
    """Returns the times of the phrase endings that DCML's annotators mark in a piece."""
    starts = measure_starts(corpus.DATA / entry["score"])
    rows = json.loads((corpus.DATA / next(iter(entry["cadences"].values()))).read_text())["harmonies"]
    ends = (row for row in rows if row.get("dcml_phrase_end") and not row["measure_suffix"])
    return [starts[str(row["measure"])] + row["offset"] for row in ends if str(row["measure"]) in starts]


def ending_sites(lone):
    """Yields the unmatched phrase endings of the reading ranked first at the end, and DCML's phrase endings that none matches."""
    placed = {}
    for row in lone:
        if row["what"] == "phrase" and row["reading"] == "top":
            placed.setdefault(row["piece"], []).append(row["time"])
            if row["matched"] is False:
                yield corpus_of(row["piece"]), "false ending", row
    pieces = corpus.manifest()
    for piece, times in placed.items():
        if corpus_of(piece) not in ("MPS", "BPS") or "cadences" not in pieces[piece]:
            continue
        for time in labeled_endings(pieces[piece]):
            if all(abs(time - other) > 1.0 for other in times):
                yield corpus_of(piece), "missed ending", {"piece": piece, "time": time}


def draw(sites):
    """Returns the sample: for each quota, sites drawn at random from distinct pieces."""
    random.seed(SEED)
    chosen = []
    for quota_corpus, kind, count in QUOTAS:
        pool = sorted(
            (s for c, k, s in sites if (c, k) == (quota_corpus, kind)), key=lambda s: (s["piece"], s["time"])
        )
        random.shuffle(pool)
        pieces = set()
        for site in pool:
            if len(pieces) < count and site["piece"] not in pieces:
                pieces.add(site["piece"])
                chosen.append((quota_corpus, kind, site))
    return chosen


def main():
    probe = [json.loads(line) for line in pathlib.Path(sys.argv[1]).read_text().splitlines()]
    lone = [json.loads(line) for line in pathlib.Path(sys.argv[2]).read_text().splitlines()]
    sites = list(cadence_sites(probe)) + list(ending_sites(lone))
    places = [
        {
            "name": f"S{index + 1:02d}",
            "corpus": corpus,
            "kind": kind,
            "piece": site["piece"],
            "time": site["time"],
            "site": site,
        }
        for index, (corpus, kind, site) in enumerate(draw(sites))
    ]
    json.dump(places, sys.stdout, indent=1)


main()
